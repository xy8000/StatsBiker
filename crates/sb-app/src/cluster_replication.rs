//! The replication use case (Cluster-Sync replication slice, CLU-20, CLU-21,
//! CLU-22, PLT-05, PLT-06, PLT-13; `docs/planning/cluster-sync-plan.md` §4.1,
//! §4.6).
//!
//! The use case owns no technology: the replication state arrives as a
//! `sb_ports::PeerReplicationState` inside the cluster snapshot, and this
//! module turns it into the DTO-near view:
//!
//! * the four state words stay the contract words (`current`, `pending`,
//!   `stale`, `blocked` — PLT-05: `pending` is a state, never an error);
//! * the HLC of the last change becomes `physMs` / `logical` / `deviceShortId`
//!   (the last four hex of the device id — the `tie-break 8f3c` of DSN-10).
//!
//! A newer scalar simply applies (2026-12-29 operator decision, plan
//! §10.12): there is no replaced-value message and no view for one.

use sb_ports::{PeerReplicationState, short_id};

pub use sb_ports::ReplicationState;

/// The HLC of the last replicated change as the view carries it: the local
/// instant, the logical counter and the short device id (`tie-break 8f3c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterHlcView {
    pub phys_ms: u64,
    pub logical: u32,
    pub device_short_id: String,
}

/// One paired peer's replication state as the view carries it — 1:1 into
/// `ClusterReplicationDto` (never `None`: a peer without any exchange reads
/// `stale`, `0 pending`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterReplicationView {
    pub state: ReplicationState,
    pub pending_count: u32,
    pub last_converged_at_ms: Option<i64>,
    pub last_hlc: Option<ClusterHlcView>,
}

impl Default for ClusterReplicationView {
    fn default() -> Self {
        Self {
            state: ReplicationState::Stale,
            pending_count: 0,
            last_converged_at_ms: None,
            last_hlc: None,
        }
    }
}

/// Map one peer's replication state to the view.
pub fn peer_replication_view(state: &PeerReplicationState) -> ClusterReplicationView {
    ClusterReplicationView {
        state: state.state,
        pending_count: state.pending_count,
        last_converged_at_ms: state.last_converged_at_ms,
        last_hlc: state.last_hlc.as_ref().map(|hlc| ClusterHlcView {
            phys_ms: hlc.phys_ms,
            logical: hlc.logical,
            device_short_id: short_id(&hlc.device_id),
        }),
    }
}

/// The one-line state word of a peer for the diagnostics log: the contract
/// word plus `pending` count (`current`, `pending 3`, `stale`, `blocked`).
pub fn replication_state_line(view: &ClusterReplicationView) -> String {
    match view.state {
        ReplicationState::Pending => format!("pending {}", view.pending_count),
        other => other.word().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::Hlc;

    fn state_with() -> PeerReplicationState {
        PeerReplicationState {
            device_id: "a41f0b2c3d4e5f60718293a4b5c6d7e8".to_string(),
            state: ReplicationState::Current,
            pending_count: 0,
            last_converged_at_ms: Some(1_798_342_697_318),
            last_hlc: Some(Hlc {
                phys_ms: 1_798_342_697_318,
                logical: 2,
                device_id: "9c1f0b2c3d4e5f60718293a4b5c6d8f3c".to_string(),
            }),
        }
    }

    #[test]
    fn the_view_maps_the_state_words_the_pending_count_and_the_hlc_short_id() {
        let view = peer_replication_view(&state_with());
        assert_eq!(view.state, ReplicationState::Current);
        assert_eq!(view.state.word(), "current");
        assert_eq!(view.pending_count, 0);
        assert_eq!(view.last_converged_at_ms, Some(1_798_342_697_318));
        let hlc = view.last_hlc.as_ref().expect("hlc present");
        assert_eq!(hlc.phys_ms, 1_798_342_697_318);
        assert_eq!(hlc.logical, 2);
        assert_eq!(hlc.device_short_id, "8f3c");
        assert_eq!(replication_state_line(&view), "current");

        let mut pending = view.clone();
        pending.state = ReplicationState::Pending;
        pending.pending_count = 3;
        assert_eq!(replication_state_line(&pending), "pending 3");
        assert_eq!(
            replication_state_line(&ClusterReplicationView::default()),
            "stale"
        );
    }
}
