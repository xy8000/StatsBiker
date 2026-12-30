//! The cluster device-management contract (Cluster-Sync-MVP plan §5.5):
//! `ClusterStateDto` and its sub-models, mapped 1:1 from
//! `sb_app::ClusterStateView`.
//!
//! Field names are camelCase on the wire (`thisDevice`, `shortId`,
//! `deviceId`, `pairedAtMs`, `keyPinned`, `lastSeenAgeMs`, `validForMs`,
//! `rollsInMs`, `protocolVersion`, `dataVersion`, `refusedReason`) — the exact
//! names `ui/src/ipc.ts` and the Cluster screen (card 3) read. The words for
//! platform (`laptop` | `phone`), transport (`wired` | `wifi` | `unknown`) and
//! the refusal reason are the `sb-ports` contract words; `pairing` is `null`
//! when no session runs, `refusedReason` and `lastSeenAgeMs` are `null` when
//! unknown. `sb-ipc` never depends on `sb-cluster`.
//!
//! Replication (replication plan §4.6): every paired peer carries one
//! `replication` object — always present, its optional fields are `null`:
//! `state` (`current` | `pending` | `stale` | `blocked`), `pendingCount`,
//! `lastConvergedAtMs` and `lastHlc { physMs, logical, deviceShortId }`. No
//! new command: the status rides in `cluster_state`. A newer scalar applies
//! silently (2026-12-29 operator decision): there is no replaced-value field.
//!
//! Pairing outcome (issue 515): `pairingOutcome` carries how the last pairing
//! attempt ended — `state` is one of `paired`, `wrong code`, `expired`,
//! `cancelled`, `refused`, `failed`, with `attemptsLeft` set for `wrong code`
//! and `reason` (a refusal reason word) for `refused`. `null` before the
//! first attempt and after a new session starts. The joining UI reads the
//! outcome from the DTO instead of matching error message text; the admitting
//! side (code shown) reads the wrong-code attempts and the cancel/refusal
//! reason from the same field.

use serde::Serialize;
use ts_rs::TS;

use sb_app::{ClusterSessionView, ClusterStateView};

/// This device (`THIS DEVICE` block of the Cluster screen).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ClusterThisDeviceDto {
    pub id: String,
    pub short_id: String,
    pub name: String,
    pub platform: String,
    pub transport: String,
}

/// One discovered device (`NEARBY` row) with its trust and link state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ClusterPeerDto {
    pub device_id: String,
    pub short_id: String,
    pub name: String,
    pub platform: String,
    pub transport: String,
    pub paired: bool,
    pub connected: bool,
    /// The device row's three-bar link level, 0–3 (CLU-19 amendment, issue
    /// 633): `0` without a live paired link, `1..=3` on the CLU-04 scale of
    /// the cluster link's own measurements.
    pub link_level: u8,
    pub refused_reason: Option<String>,
}

/// One trusted device (`PAIRED DEVICES` row).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ClusterPairedPeerDto {
    pub device_id: String,
    pub name: String,
    pub platform: String,
    pub paired_at_ms: i64,
    /// The trust-list invariant: the row carries a certificate pin.
    pub key_pinned: bool,
    /// Debounced presence (CLU-01, issue 633): lost only after 5 s without an
    /// answered keepalive.
    pub connected: bool,
    /// Milliseconds since the last keepalive frame; `null` when never seen.
    pub last_seen_age_ms: Option<u64>,
    /// The device row's three-bar link level, 0–3 (CLU-19 amendment, issue
    /// 633; 0 already through the lost rule).
    pub link_level: u8,
    /// `synced` | `syncing` | `degraded` | `error` (CLU-23, issue 635).
    pub cluster_state: String,
    /// The replication status of this peer — always present.
    pub replication: ClusterReplicationDto,
}

/// The HLC of the last replicated change (`tie-break 8f3c` is
/// `deviceShortId`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ClusterHlcDto {
    pub phys_ms: u64,
    pub logical: u32,
    pub device_short_id: String,
}

/// The replication status of one paired peer (replication plan §4.6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ClusterReplicationDto {
    /// `current` | `pending` | `stale` | `blocked`.
    pub state: String,
    /// Changes this peer has not confirmed yet (a count, never an error).
    pub pending_count: u32,
    pub last_converged_at_ms: Option<i64>,
    pub last_hlc: Option<ClusterHlcDto>,
}

/// One refused device (`REFUSED` row) with the reason word.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ClusterRefusedPeerDto {
    pub device_id: String,
    pub name: String,
    pub platform: String,
    pub asked_at_ms: i64,
    pub reason: String,
}

/// The running pairing session as the display needs it: the six raw digits
/// (the UI groups them as `418 907`), the remaining validity and the time to
/// the next 30 s roll.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ClusterPairingDto {
    pub code: String,
    pub valid_for_ms: u64,
    pub rolls_in_ms: u64,
}

/// How the last pairing attempt ended (issue 515, issue 542): `state` is one
/// of `paired`, `wrong code`, `expired`, `cancelled`, `refused`, `failed`.
/// `attemptsLeft` is set for `wrong code` and `null` for every other state.
///
/// `reason` names why the attempt did not pair and is `null` for `paired`,
/// `wrong code`, `expired` and `cancelled`:
///
/// - `refused`: the refusal reason word sent by the other device —
///   `not in the trust list` (unpaired, no running pairing session on the
///   admitting device, or a certificate that does not match the pin),
///   `protocol version`, `data version`, `code expired`, `code cancelled`;
/// - `failed`: the failure reason word of the attempt —
///   `host not found` (the host is not on this network), `invalid code` (not
///   a six-digit code; nothing was dialed), `unreachable` (no connection to
///   the host could be opened), `no answer` (the other device took the
///   connection but did not answer inside the handshake window), `bad reply`
///   (the answer does not belong to the handshake, or its confirmation does
///   not match the code), `refused` (the other device refused without one of
///   the refusal words above), `link dropped` (the connection broke while
///   pairing, before the answer), `unknown` (a cause that fits none of these
///   words — the error dialog states that the cause is unknown; the raw
///   diagnostic detail is never part of this contract).
///
/// Clients read the word instead of matching message text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ClusterPairingOutcomeDto {
    pub state: String,
    pub attempts_left: Option<u8>,
    pub reason: Option<String>,
}

/// The full cluster state: every command answers with this document, never a
/// delta (plan §5.5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ClusterStateDto {
    pub this_device: ClusterThisDeviceDto,
    pub nearby: Vec<ClusterPeerDto>,
    pub paired: Vec<ClusterPairedPeerDto>,
    pub refused: Vec<ClusterRefusedPeerDto>,
    pub pairing: Option<ClusterPairingDto>,
    /// How the last pairing attempt ended (issue 515, issue 542); `null`
    /// before the first attempt and after a new session starts. `reason`
    /// carries the refusal reason word for `refused` and the failure reason
    /// word for `failed`: `host not found`, `invalid code`, `unreachable`,
    /// `no answer`, `bad reply`, `refused`, `link dropped`, `unknown` (see
    /// `ClusterPairingOutcomeDto`).
    pub pairing_outcome: Option<ClusterPairingOutcomeDto>,
    pub protocol_version: u16,
    pub data_version: u32,
    pub discovery: String,
    /// `synced` | `syncing` | `degraded` | `error` | `null` — the cluster word
    /// (CLU-23, issue 635): the worst of the paired rows, `null` when nothing
    /// is paired. It stays for the Diagnostics cluster log; the Cluster screen
    /// prints `clusterStatus` only.
    pub cluster_state: Option<String>,
    /// The big cluster status head of the Cluster screen (issue 668, design
    /// comment §3.1/§3.3): never null, one of `no session`, `joining`,
    /// `reconnecting`, `no quorum`, `synced`, `syncing`, `degraded`, `error`.
    /// Built by the core's precedence table and held by the core's settle latch
    /// on the 2 s recompute (discrete words at once, a worse sample word after
    /// 2 recomputes, a better one after 5 recomputes and 10 s of dwell), so the
    /// head never flickers on a single sample (NFR-53). The UI reads this word
    /// only — no timer on the client.
    pub cluster_status: String,
    /// The session block (Cluster-Session plan §4.6): `null` when no session
    /// runs. It carries no weight and no reach (NFR-55 by construction).
    pub session: Option<ClusterSessionDto>,
}

/// The quorum block of the session (`QUORUM` section, CLU-06): N, the
/// majority, whether the quorum is held and the N = 2 pair rule (`pair`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ClusterSessionQuorumDto {
    pub members: u32,
    pub quorum: u32,
    pub held: bool,
    /// The N = 2 pair rule: one voter (the Main), the Mirror a learner.
    pub pair: bool,
}

/// One member row of the session (`MEMBERS`, CLU-03, CLU-13, CLU-19).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ClusterSessionMemberDto {
    pub device_id: String,
    pub name: String,
    pub platform: String,
    /// `main` | `mirrored` | `joining` | `lost` | `displayOnly`.
    pub role: String,
    /// `current` | `silent` | `lost`.
    pub presence: String,
    /// `wired` | `wifi` | `unknown`.
    pub transport: String,
    /// The peripheral kinds this member currently owns.
    pub owns: Vec<String>,
    /// CLU-13: a display-only member (no radio, owns nothing, counts toward
    /// quorum).
    pub display_only: bool,
}

/// The active on-demand permit of one peripheral (CLU-07): holder, fence and
/// the remaining validity at the read instant (`null` while nothing is
/// written).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ClusterSessionPermitDto {
    pub holder_device_id: String,
    pub fence: u64,
    pub expires_in_ms: u64,
}

/// One lease row of the peripheral inventory (`LEASES`, CLU-15, CLU-19):
/// owner + active permit, the capability word, the link score 1–3 with the
/// measurements behind it, the row state and the proxied path. **No `weight`
/// and no `reach`** — NFR-55 holds by construction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ClusterSessionLeaseDto {
    pub peripheral_id: String,
    pub name: String,
    pub kind: String,
    pub owner_device_id: String,
    pub owner_device_name: String,
    /// `control` | `read`.
    pub capability: String,
    /// The link score 1–3 (three bars).
    pub score: u8,
    pub rssi_dbm: Option<i16>,
    pub rtt_p95_ms: Option<u32>,
    pub loss_permille: Option<u32>,
    /// `null` while nothing is written (on-demand permit, CLU-07).
    pub active_permit: Option<ClusterSessionPermitDto>,
    /// `permit` | `lost` | `halted` | `stale`.
    pub state: String,
    pub via_device_id: Option<String>,
    pub via_device_name: Option<String>,
    pub received_age_ms: Option<u64>,
}

/// One row of the read-only `KNOWN` section (Q66 = b): a remembered device of
/// one member — name, role word, priority rank and the member that remembers
/// it. No control affordance and no score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ClusterSessionKnownDto {
    pub device_id: String,
    pub name: String,
    /// `control` | `power` | `cadence` | `heart_rate` | `speed`.
    pub role: String,
    /// The 1-based rank in the source-priority list of the role's metric;
    /// `null` for `control` and for a device the priority does not list.
    pub priority: Option<u32>,
    pub remembered_by_device_id: String,
    pub remembered_by_device_name: String,
}

/// The newest notice of the session (CLU-12): kind word, severity word and
/// instant; the UI resolves the copy from the kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ClusterSessionNoticeDto {
    /// `role_change` | `link_step` | `quorum_loss` | `quorum_restored` |
    /// `controller_change` | `peripheral_lost` | `claim_conflict` |
    /// `no_eligible_main` | `pairing_request` | `record_only` | `not_applied`.
    pub kind: String,
    /// `info` | `warning`.
    pub severity: String,
    pub at_ms: i64,
}

/// The session block of `ClusterStateDto` (Cluster-Session plan §4.6):
/// session identity, this device's role and fence, quorum, membership,
/// peripheral inventory with owner and active permit, the drop-rule flag and
/// the newest notice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ClusterSessionDto {
    /// 32 hex; equals `rideId` only once the ride started.
    pub session_id: String,
    /// `null` before Start.
    pub ride_id: Option<String>,
    /// `main` | `mirrored` | `joining` | `lost` | `displayOnly`.
    pub role: String,
    pub fence: u64,
    pub quorum: ClusterSessionQuorumDto,
    pub members: Vec<ClusterSessionMemberDto>,
    pub leases: Vec<ClusterSessionLeaseDto>,
    /// The drop rule (Q19/Q20): `true` while the overview states
    /// `reconnecting cluster`.
    pub reconnecting: bool,
    /// CLU-15: `true` while the ride runs with no controllable trainer in the
    /// inventory (record-only: clock and recording run, no setpoint written).
    pub record_only: bool,
    /// The read-only `KNOWN` section (Q66 = b): every member's remembered
    /// device list — names, roles and priority only, no control and no score.
    pub known: Vec<ClusterSessionKnownDto>,
    /// The newest notice, or `null`.
    pub notice: Option<ClusterSessionNoticeDto>,
}

/// Map the session view to its DTO block.
pub fn cluster_session_dto(view: &ClusterSessionView) -> ClusterSessionDto {
    ClusterSessionDto {
        session_id: view.session_id.clone(),
        ride_id: view.ride_id.clone(),
        role: view.role.word().to_string(),
        fence: view.fence,
        quorum: ClusterSessionQuorumDto {
            members: view.quorum.members,
            quorum: view.quorum.quorum,
            held: view.quorum.held,
            pair: view.quorum.pair,
        },
        members: view
            .members
            .iter()
            .map(|member| ClusterSessionMemberDto {
                device_id: member.device_id.clone(),
                name: member.name.clone(),
                platform: member.platform.word().to_string(),
                role: member.role.word().to_string(),
                presence: member.presence.word().to_string(),
                transport: member.transport.word().to_string(),
                owns: member.owns.clone(),
                display_only: member.display_only,
            })
            .collect(),
        leases: view
            .leases
            .iter()
            .map(|lease| ClusterSessionLeaseDto {
                peripheral_id: lease.peripheral_id.clone(),
                name: lease.name.clone(),
                kind: lease.kind.clone(),
                owner_device_id: lease.owner_device_id.clone(),
                owner_device_name: lease.owner_device_name.clone(),
                capability: lease.capability.word().to_string(),
                score: lease.score,
                rssi_dbm: lease.rssi_dbm,
                rtt_p95_ms: lease.rtt_p95_ms,
                loss_permille: lease.loss_permille,
                active_permit: lease
                    .active_permit
                    .as_ref()
                    .map(|permit| ClusterSessionPermitDto {
                        holder_device_id: permit.holder_device_id.clone(),
                        fence: permit.fence,
                        expires_in_ms: permit.expires_in_ms,
                    }),
                state: lease.state.word().to_string(),
                via_device_id: lease.via_device_id.clone(),
                via_device_name: lease.via_device_name.clone(),
                received_age_ms: lease.received_age_ms,
            })
            .collect(),
        reconnecting: view.reconnecting,
        record_only: view.record_only,
        known: view
            .known
            .iter()
            .map(|known| ClusterSessionKnownDto {
                device_id: known.device_id.clone(),
                name: known.name.clone(),
                role: known.role.clone(),
                priority: known.priority,
                remembered_by_device_id: known.remembered_by_device_id.clone(),
                remembered_by_device_name: known.remembered_by_device_name.clone(),
            })
            .collect(),
        notice: view.notice.as_ref().map(|notice| ClusterSessionNoticeDto {
            kind: notice.kind.word().to_string(),
            severity: notice.severity.word().to_string(),
            at_ms: notice.at_ms,
        }),
    }
}

/// Map the use-case view to the DTO.
pub fn cluster_state_dto(view: &ClusterStateView) -> ClusterStateDto {
    ClusterStateDto {
        this_device: ClusterThisDeviceDto {
            id: view.this_device.id.clone(),
            short_id: view.this_device.short_id.clone(),
            name: view.this_device.name.clone(),
            platform: view.this_device.platform.word().to_string(),
            transport: view.this_device.transport.word().to_string(),
        },
        nearby: view
            .nearby
            .iter()
            .map(|peer| ClusterPeerDto {
                device_id: peer.advert.id.clone(),
                short_id: sb_app::short_id(&peer.advert.id),
                name: peer.advert.name.clone(),
                platform: peer.advert.platform.word().to_string(),
                transport: peer.advert.transport.word().to_string(),
                paired: peer.paired,
                connected: peer.connected,
                link_level: peer.link_level,
                refused_reason: peer.refused_reason.map(|reason| reason.word().to_string()),
            })
            .collect(),
        paired: view
            .paired
            .iter()
            .map(|peer| ClusterPairedPeerDto {
                device_id: peer.peer.device_id.clone(),
                name: peer.peer.name.clone(),
                platform: peer.peer.platform.word().to_string(),
                paired_at_ms: peer.peer.paired_at_ms,
                key_pinned: peer.key_pinned,
                connected: peer.connected,
                last_seen_age_ms: peer.last_seen_age_ms,
                link_level: peer.link_level,
                cluster_state: peer.cluster_state.word().to_string(),
                replication: ClusterReplicationDto {
                    state: peer.replication.state.word().to_string(),
                    pending_count: peer.replication.pending_count,
                    last_converged_at_ms: peer.replication.last_converged_at_ms,
                    last_hlc: peer.replication.last_hlc.as_ref().map(|hlc| ClusterHlcDto {
                        phys_ms: hlc.phys_ms,
                        logical: hlc.logical,
                        device_short_id: hlc.device_short_id.clone(),
                    }),
                },
            })
            .collect(),
        refused: view
            .refused
            .iter()
            .map(|row| ClusterRefusedPeerDto {
                device_id: row.device_id.clone(),
                name: row.name.clone(),
                platform: row.platform.word().to_string(),
                asked_at_ms: row.asked_at_ms,
                reason: row.reason.word().to_string(),
            })
            .collect(),
        pairing: view.pairing.as_ref().map(|pairing| ClusterPairingDto {
            code: pairing.code.clone(),
            valid_for_ms: pairing.valid_for_ms,
            rolls_in_ms: pairing.rolls_in_ms,
        }),
        pairing_outcome: view
            .pairing_outcome
            .map(|outcome| ClusterPairingOutcomeDto {
                state: outcome.word().to_string(),
                attempts_left: outcome.attempts_left(),
                reason: outcome
                    .refusal_reason()
                    .map(|reason| reason.word().to_string())
                    .or_else(|| {
                        outcome
                            .failure_reason()
                            .map(|reason| reason.word().to_string())
                    }),
            }),
        protocol_version: view.protocol_version,
        data_version: view.data_version,
        discovery: view.discovery.word().to_string(),
        cluster_state: view.cluster_state.map(|state| state.word().to_string()),
        cluster_status: view.cluster_status.word().to_string(),
        session: view.session.as_ref().map(cluster_session_dto),
    }
}
