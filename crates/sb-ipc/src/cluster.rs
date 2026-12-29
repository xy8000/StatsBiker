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
//! `lastConvergedAtMs`, `lastHlc { physMs, logical, deviceShortId }` and
//! `lastReplaced { key, oldValue, newValue, fromDeviceId, fromDeviceName,
//! atMs }`. No new command: the status rides in `cluster_state`.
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

use sb_app::ClusterStateView;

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
    pub connected: bool,
    /// Milliseconds since the last keepalive frame; `null` when never seen.
    pub last_seen_age_ms: Option<u64>,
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

/// The replaced local value of the last exchange: the machine key word
/// (`ftp`, `maxHrBpm`, …), the old and the new value as text and the peer
/// that sent the new value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ClusterReplacedValueDto {
    pub key: String,
    pub old_value: String,
    pub new_value: String,
    pub from_device_id: String,
    pub from_device_name: String,
    pub at_ms: i64,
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
    pub last_replaced: Option<ClusterReplacedValueDto>,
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
                replication: ClusterReplicationDto {
                    state: peer.replication.state.word().to_string(),
                    pending_count: peer.replication.pending_count,
                    last_converged_at_ms: peer.replication.last_converged_at_ms,
                    last_hlc: peer.replication.last_hlc.as_ref().map(|hlc| ClusterHlcDto {
                        phys_ms: hlc.phys_ms,
                        logical: hlc.logical,
                        device_short_id: hlc.device_short_id.clone(),
                    }),
                    last_replaced: peer.replication.last_replaced.as_ref().map(|row| {
                        ClusterReplacedValueDto {
                            key: row.key.clone(),
                            old_value: row.old_value.clone(),
                            new_value: row.new_value.clone(),
                            from_device_id: row.from_device_id.clone(),
                            from_device_name: row.from_device_name.clone(),
                            at_ms: row.at_ms,
                        }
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
    }
}
