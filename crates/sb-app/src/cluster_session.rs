//! The cluster-session use case (Cluster-Session plan §4.1, §4.6; CLU-03,
//! CLU-06, CLU-07, CLU-10, CLU-15, CLU-19, PLT-03).
//!
//! The snapshot's session block ([`ClusterSessionState`]) becomes the
//! DTO-near view [`ClusterSessionView`]: the same rows, words and arithmetic
//! (`expiresInMs` = the remaining validity at the read instant), plus the
//! notice copy key of each notice kind.
//!
//! **The internal-weight guard (NFR-55).** The election weight and the reach
//! live in `sb-domain::cluster_session` and stop there. No view type in this
//! module has a field for either — a peripheral carries its **link score**
//! (1–3, the three bars the UI shows) and the measurements behind it, a
//! member carries role, presence and ownership. [`session_view`] is the one
//! constructor of a [`ClusterSessionView`], so a device rating cannot reach a
//! DTO, a screen, a notice, a log line or an accessibility node by
//! construction.
//!
//! **No read-only mirror and no `Take over`** (Q16 = c, Q65 = a): the cluster
//! elects and heals itself; the view carries no take-over affordance and no
//! command is added to the registry.

use sb_domain::Presence;
use sb_ports::{
    ClusterPlatform, ClusterSessionKnownDevice, ClusterSessionLease, ClusterSessionMember,
    ClusterSessionNotice, ClusterSessionPermit, ClusterSessionState, ClusterTransportKind,
    LinkScore, NoticeSeverity, PeripheralCapability, PeripheralState, SessionMemberRole,
    SessionNoticeKind,
};

/// The quorum block of the session view (`members` = N, `quorum`, `held`,
/// the N = 2 `pair` rule).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClusterSessionQuorumView {
    pub members: u32,
    pub quorum: u32,
    pub held: bool,
    pub pair: bool,
}

/// One member row (`MEMBERS`): role, presence, transport and ownership.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterSessionMemberView {
    pub device_id: String,
    pub name: String,
    pub platform: ClusterPlatform,
    pub role: SessionMemberRole,
    pub presence: Presence,
    pub transport: ClusterTransportKind,
    pub owns: Vec<String>,
    pub display_only: bool,
}

/// The active on-demand permit of one peripheral with the remaining validity
/// at the read instant (`expiresInMs`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterSessionPermitView {
    pub holder_device_id: String,
    pub fence: u64,
    pub expires_in_ms: u64,
}

/// One lease row (`LEASES`): the peripheral, its owner, the capability word,
/// the link score 1–3 with the measurements behind it, the optional active
/// permit, the row state and the proxied path. **No `weight`, no `reach`.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterSessionLeaseView {
    pub peripheral_id: String,
    pub name: String,
    pub kind: String,
    pub owner_device_id: String,
    pub owner_device_name: String,
    pub capability: PeripheralCapability,
    /// The link score value 1–3 (three bars).
    pub score: u8,
    pub rssi_dbm: Option<i16>,
    pub rtt_p95_ms: Option<u32>,
    pub loss_permille: Option<u32>,
    pub active_permit: Option<ClusterSessionPermitView>,
    pub state: PeripheralState,
    pub via_device_id: Option<String>,
    pub via_device_name: Option<String>,
    pub received_age_ms: Option<u64>,
}

/// The newest notice of the session: kind, severity, instant and the copy
/// key the UI resolves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterSessionNoticeView {
    pub kind: SessionNoticeKind,
    pub severity: NoticeSeverity,
    pub at_ms: i64,
}

/// One row of the read-only `KNOWN` section on every member (Q66 = b): a
/// remembered device of one member — name, role, priority, the member that
/// remembers it. **No control affordance and no score**: there is no field
/// for either.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterSessionKnownView {
    pub device_id: String,
    pub name: String,
    pub role: String,
    pub priority: Option<u32>,
    pub remembered_by_device_id: String,
    pub remembered_by_device_name: String,
}

/// The session view (plan §4.6 session block): 1:1 into `ClusterSessionDto`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterSessionView {
    pub session_id: String,
    pub ride_id: Option<String>,
    pub role: SessionMemberRole,
    pub fence: u64,
    pub quorum: ClusterSessionQuorumView,
    pub members: Vec<ClusterSessionMemberView>,
    pub leases: Vec<ClusterSessionLeaseView>,
    pub reconnecting: bool,
    /// CLU-15: `true` while the ride runs with no controllable trainer in the
    /// inventory (record-only: clock and recording run, no setpoint written).
    pub record_only: bool,
    /// The read-only `KNOWN` section (Q66 = b).
    pub known: Vec<ClusterSessionKnownView>,
    pub notice: Option<ClusterSessionNoticeView>,
}

/// The remaining validity of a permit at `now_ms` (never below zero, never a
/// panic on a clock jump): `expiresInMs` of the contract.
pub fn permit_expires_in_ms(permit: &ClusterSessionPermit, now_ms: i64) -> u64 {
    let remaining = permit.expires_at_ms.saturating_sub(now_ms);
    u64::try_from(remaining).unwrap_or(0)
}

/// The copy key of one notice kind (the UI's string table resolves the word;
/// the contract carries the kind word, never the text — CLU-12, PLT-03).
pub fn notice_copy_key(kind: SessionNoticeKind) -> &'static str {
    match kind {
        SessionNoticeKind::RoleChange => "cluster.notice.role_change",
        SessionNoticeKind::LinkStep => "cluster.notice.link_step",
        SessionNoticeKind::QuorumLoss => "cluster.notice.quorum_loss",
        SessionNoticeKind::QuorumRestored => "cluster.notice.quorum_restored",
        SessionNoticeKind::ControllerChange => "cluster.notice.controller_change",
        SessionNoticeKind::PeripheralLost => "cluster.notice.peripheral_lost",
        SessionNoticeKind::ClaimConflict => "cluster.notice.claim_conflict",
        SessionNoticeKind::NoEligibleMain => "cluster.notice.no_eligible_main",
        SessionNoticeKind::PairingRequest => "cluster.notice.pairing_request",
        SessionNoticeKind::RecordOnly => "cluster.notice.record_only",
        SessionNoticeKind::NotApplied => "cluster.notice.not_applied",
    }
}

fn member_view(member: &ClusterSessionMember) -> ClusterSessionMemberView {
    ClusterSessionMemberView {
        device_id: member.device_id.clone(),
        name: member.name.clone(),
        platform: member.platform,
        role: member.role,
        presence: member.presence,
        transport: member.transport,
        owns: member.owns.clone(),
        display_only: member.display_only,
    }
}

fn lease_view(lease: &ClusterSessionLease, now_ms: i64) -> ClusterSessionLeaseView {
    ClusterSessionLeaseView {
        peripheral_id: lease.peripheral_id.clone(),
        name: lease.name.clone(),
        kind: lease.kind.clone(),
        owner_device_id: lease.owner_device_id.clone(),
        owner_device_name: lease.owner_device_name.clone(),
        capability: lease.capability,
        score: score_value(lease.score),
        rssi_dbm: lease.rssi_dbm,
        rtt_p95_ms: lease.rtt_p95_ms,
        loss_permille: lease.loss_permille,
        active_permit: lease
            .active_permit
            .as_ref()
            .map(|permit| permit_view(permit, now_ms)),
        state: lease.state,
        via_device_id: lease.via_device_id.clone(),
        via_device_name: lease.via_device_name.clone(),
        received_age_ms: lease.received_age_ms,
    }
}

/// The active permit with its remaining validity at `now_ms`.
pub fn permit_view(permit: &ClusterSessionPermit, now_ms: i64) -> ClusterSessionPermitView {
    ClusterSessionPermitView {
        holder_device_id: permit.holder_device_id.clone(),
        fence: permit.fence,
        expires_in_ms: permit_expires_in_ms(permit, now_ms),
    }
}

fn notice_view(notice: &ClusterSessionNotice) -> ClusterSessionNoticeView {
    ClusterSessionNoticeView {
        kind: notice.kind,
        severity: notice.severity,
        at_ms: notice.at_ms,
    }
}

fn known_view(known: &ClusterSessionKnownDevice) -> ClusterSessionKnownView {
    ClusterSessionKnownView {
        device_id: known.device_id.clone(),
        name: known.name.clone(),
        role: known.role.clone(),
        priority: known.priority,
        remembered_by_device_id: known.remembered_by_device_id.clone(),
        remembered_by_device_name: known.remembered_by_device_name.clone(),
    }
}

/// The link score value 1–3 as the view carries it (the displayed bars).
fn score_value(score: LinkScore) -> u8 {
    score.value()
}

/// Build the session view from the snapshot's session block and the read
/// instant. The only constructor: nothing here copies a weight or a reach.
pub fn session_view(state: &ClusterSessionState, now_ms: i64) -> ClusterSessionView {
    ClusterSessionView {
        session_id: state.session_id.clone(),
        ride_id: state.ride_id.clone(),
        role: state.role,
        fence: state.fence,
        quorum: ClusterSessionQuorumView {
            members: state.quorum.members,
            quorum: state.quorum.quorum,
            held: state.quorum.held,
            pair: state.quorum.pair,
        },
        members: state.members.iter().map(member_view).collect(),
        leases: state
            .leases
            .iter()
            .map(|lease| lease_view(lease, now_ms))
            .collect(),
        reconnecting: state.reconnecting,
        record_only: state.record_only,
        known: state.known.iter().map(known_view).collect(),
        notice: state.notice.as_ref().map(notice_view),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_domain::{MemberKind, SessionRole};
    use sb_ports::{ClusterSessionPermit, ClusterSessionQuorum};

    fn sample_state() -> ClusterSessionState {
        ClusterSessionState {
            session_id: "b41c0d5e6f7a8b9c0d1e2f3a4b5c6d7e".to_string(),
            ride_id: None,
            role: SessionMemberRole::Main,
            fence: 7,
            quorum: ClusterSessionQuorum {
                members: 3,
                quorum: 2,
                held: true,
                pair: false,
            },
            members: vec![
                ClusterSessionMember {
                    device_id: "9c1f4a2b7d8e3f6051a2b3c4d5e6f708".to_string(),
                    name: "LP-XPS 15".to_string(),
                    platform: ClusterPlatform::Laptop,
                    role: SessionMemberRole::Main,
                    presence: Presence::Current,
                    transport: ClusterTransportKind::Wired,
                    owns: vec!["trainer".to_string()],
                    display_only: false,
                },
                ClusterSessionMember {
                    device_id: "b07d2e4f6a8c0e1f2a3b4c5d6e7f8a9b".to_string(),
                    name: "Google TV".to_string(),
                    platform: ClusterPlatform::Laptop,
                    role: SessionMemberRole::DisplayOnly,
                    presence: Presence::Current,
                    transport: ClusterTransportKind::Wifi,
                    owns: Vec::new(),
                    display_only: true,
                },
            ],
            leases: vec![ClusterSessionLease {
                peripheral_id: "tacx-neo-2t".to_string(),
                name: "Tacx NEO 2T".to_string(),
                kind: "trainer".to_string(),
                owner_device_id: "9c1f4a2b7d8e3f6051a2b3c4d5e6f708".to_string(),
                owner_device_name: "LP-XPS 15".to_string(),
                capability: PeripheralCapability::Control,
                score: LinkScore::THREE,
                rssi_dbm: Some(-52),
                rtt_p95_ms: Some(18),
                loss_permille: Some(2),
                active_permit: Some(ClusterSessionPermit {
                    holder_device_id: "9c1f4a2b7d8e3f6051a2b3c4d5e6f708".to_string(),
                    fence: 7,
                    expires_at_ms: 1_798_342_699_100,
                }),
                state: PeripheralState::Permit,
                via_device_id: None,
                via_device_name: None,
                received_age_ms: None,
            }],
            reconnecting: false,
            record_only: true,
            known: vec![ClusterSessionKnownDevice {
                device_id: "tacx-neo-2t".to_string(),
                name: "Tacx NEO 2T".to_string(),
                role: "control".to_string(),
                priority: None,
                remembered_by_device_id: "9c1f4a2b7d8e3f6051a2b3c4d5e6f708".to_string(),
                remembered_by_device_name: "LP-XPS 15".to_string(),
            }],
            notice: Some(ClusterSessionNotice {
                kind: SessionNoticeKind::RoleChange,
                severity: NoticeSeverity::Info,
                at_ms: 1_798_342_697_000,
            }),
        }
    }

    #[test]
    fn the_session_view_maps_the_snapshot_rows_and_computes_the_permit_expiry() {
        let state = sample_state();
        let view = session_view(&state, 1_798_342_697_000);
        assert_eq!(view.session_id, state.session_id);
        assert_eq!(view.ride_id, None);
        assert_eq!(view.role, SessionMemberRole::Main);
        assert_eq!(view.fence, 7);
        assert_eq!(
            view.quorum,
            ClusterSessionQuorumView {
                members: 3,
                quorum: 2,
                held: true,
                pair: false
            }
        );
        assert_eq!(view.members.len(), 2);
        assert_eq!(view.members[0].owns, vec!["trainer".to_string()]);
        assert!(!view.members[0].display_only);
        assert_eq!(view.members[1].role, SessionMemberRole::DisplayOnly);
        assert!(view.members[1].display_only);
        assert_eq!(view.leases.len(), 1);
        let lease = &view.leases[0];
        assert_eq!(lease.capability, PeripheralCapability::Control);
        assert_eq!(lease.score, 3);
        assert_eq!(lease.rssi_dbm, Some(-52));
        assert_eq!(lease.state, PeripheralState::Permit);
        // 2.1 s were left at the read instant.
        assert_eq!(lease.active_permit.as_ref().unwrap().fence, 7);
        assert_eq!(lease.active_permit.as_ref().unwrap().expires_in_ms, 2_100);
        // A read after the expiry answers zero, never a negative number.
        let later = session_view(&state, 1_798_342_700_500);
        assert_eq!(
            later.leases[0]
                .active_permit
                .as_ref()
                .unwrap()
                .expires_in_ms,
            0
        );
        assert_eq!(
            view.notice.as_ref().unwrap().kind,
            SessionNoticeKind::RoleChange
        );
        assert_eq!(view.notice.as_ref().unwrap().severity, NoticeSeverity::Info);
        assert!(!view.reconnecting);
        // CLU-15: the record-only flag and the read-only KNOWN section pass
        // through with name, role and priority — no control and no score.
        assert!(view.record_only);
        assert_eq!(view.known.len(), 1);
        assert_eq!(view.known[0].name, "Tacx NEO 2T");
        assert_eq!(view.known[0].role, "control");
        assert_eq!(view.known[0].priority, None);
        assert_eq!(view.known[0].remembered_by_device_name, "LP-XPS 15");
        let known_debug = format!("{:?}", view.known[0]).to_lowercase();
        assert!(!known_debug.contains("control_device"), "{known_debug}");
        assert!(!known_debug.contains("score"), "{known_debug}");
        assert!(!known_debug.contains("permit"), "{known_debug}");
    }

    #[test]
    fn the_view_carries_no_weight_and_no_reach() {
        // NFR-55 by construction: the election weight and the reach live in
        // the domain only. The session view has no field for either — the
        // debug shape of a fully filled view names neither word.
        let view = session_view(&sample_state(), 1_798_342_697_000);
        let debug = format!("{view:?}").to_lowercase();
        assert!(!debug.contains("weight"), "{debug}");
        assert!(!debug.contains("reach"), "{debug}");
        // The link score the UI shows is the 1–3 peripheral score.
        assert_eq!(view.leases[0].score, LinkScore::THREE.value());
    }

    #[test]
    fn every_notice_kind_has_its_own_copy_key() {
        let mut keys: Vec<&str> = SessionNoticeKind::ALL
            .iter()
            .map(|kind| notice_copy_key(*kind))
            .collect();
        assert_eq!(keys.len(), SessionNoticeKind::ALL.len());
        for (key, kind) in keys
            .iter()
            .zip(SessionNoticeKind::ALL.iter())
            .map(|(key, kind)| (*key, *kind))
        {
            assert_eq!(key, format!("cluster.notice.{}", kind.word()));
        }
        let total = keys.len();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), total, "every notice kind has its own key");
    }

    #[test]
    fn the_view_build_carries_the_snapshot_session_block() {
        // `build_view` maps the snapshot's session block into the view and
        // computes `expiresInMs` against the clock (CS-03, plan §4.6).
        let service = sb_testkit::FakeClusterService::new(
            sb_testkit::fake_this_device("self", "LP-XPS 15", ClusterPlatform::Laptop),
            1_000,
        );
        let state = sample_state();
        service.set_session(Some(state.clone()));
        let clock = service.clock();
        assert!(
            crate::cluster::cluster_state(&service, &clock)
                .unwrap()
                .session
                .is_some()
        );
        let view = crate::cluster::cluster_state(&service, &clock).unwrap();
        let session = view.session.expect("the session block is carried");
        assert_eq!(session.session_id, state.session_id);
        assert_eq!(session.members.len(), 2);
        assert_eq!(
            session.leases[0]
                .active_permit
                .as_ref()
                .unwrap()
                .expires_in_ms,
            1_798_342_699_100u64 - 1_000
        );
        // No session in the snapshot reads as no block.
        service.set_session(None);
        assert!(
            crate::cluster::cluster_state(&service, &clock)
                .unwrap()
                .session
                .is_none()
        );
    }

    #[test]
    fn the_display_only_role_word_and_the_pair_quorum_pass_through() {
        let mut state = sample_state();
        state.role = SessionMemberRole::DisplayOnly;
        state.quorum = ClusterSessionQuorum {
            members: 2,
            quorum: 1,
            held: true,
            pair: true,
        };
        let view = session_view(&state, 0);
        assert_eq!(view.role.word(), "displayOnly");
        assert!(view.quorum.pair);
        assert_eq!(view.quorum.quorum, 1);
        assert_eq!(
            SessionMemberRole::from_parts(SessionRole::Main, MemberKind::DisplayOnly),
            SessionMemberRole::DisplayOnly
        );
        assert_eq!(
            notice_copy_key(SessionNoticeKind::NoEligibleMain),
            "cluster.notice.no_eligible_main"
        );
        assert_eq!(
            notice_copy_key(SessionNoticeKind::ClaimConflict),
            "cluster.notice.claim_conflict"
        );
        assert_eq!(
            notice_copy_key(SessionNoticeKind::RecordOnly),
            "cluster.notice.record_only"
        );
    }
}
