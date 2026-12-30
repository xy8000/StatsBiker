//! The cluster session lane — skeleton (CS-01, Cluster-Session plan §4.1/§4.4).
//!
//! CS-01 lands only the **dependency gate**: `openraft` 0.10 (the maintained
//! Raft implementation of the session group, §13.1), `loro` 1.21 (the CRDT
//! that carries the replicated session state, §13.2, Q62 = a) and the lane's
//! private current-thread `tokio` runtime, all behind this crate's `session`
//! feature (Q63 = a). Nothing async crosses the crate boundary: the ports stay
//! synchronous (ADR-0005 §2).
//!
//! CS-04 fills the lane in (`session/raft.rs`: the openraft group over the
//! trust connection, the frames of protocol 4), CS-09 the replicated document
//! (`session/state.rs`). Until then this module only names one openraft and
//! one loro type so the gate is proved by a compiling crate.

use loro::LoroDoc;
use openraft::Raft;

/// The Raft handle of the session group (CLU-06); the `RaftTypeConfig` with
/// the in-memory log/store and the network over the trust connection lands
/// with CS-04.
pub type SessionRaft<C> = Raft<C>;

/// The async runtime of the session group: `openraft` 0.10 is runtime-agnostic
/// (`openraft-rt`), so the type config CS-04 writes names this adapter as its
/// `AsyncRuntime` — openraft's own `tokio-rt` and `clap` features stay off.
pub type SessionExecutor = openraft_rt_tokio::TokioRuntime;

/// The replicated session document (CLU-08, CLU-09): one `loro` document per
/// session, snapshotted for a late joiner with `ExportMode::Snapshot`. The
/// schema and the merge loop land with CS-09.
pub fn session_document() -> LoroDoc {
    LoroDoc::new()
}

/// The session lane's own executor (ADR-0005 §2): one private current-thread
/// `tokio` runtime on the lane's thread, driving openraft's timers and tasks.
/// Built by CS-04; nothing above the port awaits.
pub fn session_runtime() -> std::io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_session_skeleton_names_one_openraft_and_one_loro_type() {
        let doc = session_document();
        let snapshot = doc
            .export(loro::ExportMode::Snapshot)
            .expect("a fresh loro document snapshots");
        assert!(!snapshot.is_empty());

        let runtime = session_runtime().expect("the current-thread session runtime builds");
        assert_eq!(runtime.block_on(async { 2 + 2 }), 4);
    }
}
