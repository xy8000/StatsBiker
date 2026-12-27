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
    pub protocol_version: u16,
    pub data_version: u32,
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
        protocol_version: view.protocol_version,
        data_version: view.data_version,
    }
}
