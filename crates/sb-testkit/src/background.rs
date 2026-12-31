//! The cluster keep-alive double and the background calls a shell test can
//! read back (PLT-22, CLU-21; issue #694).
//!
//! The shell's `sb-cluster` lane asks `ClusterKeepAlivePort` to hold the
//! phone's background lifetime while the phone has something to replicate
//! (a paired peer, an open pairing window or a running cluster session) and
//! to release it when none holds. This double records every call and can
//! refuse them the way a phone without the runtime prerequisite does.

use std::sync::{Arc, Mutex, MutexGuard};

use sb_ports::ClusterKeepAlivePort;

#[derive(Debug)]
struct State {
    calls: Vec<bool>,
    active: bool,
    accept: bool,
}

/// An in-memory `ClusterKeepAlivePort` double: records every call and tracks
/// the accepted state. Clones share the same record, so a test keeps a handle
/// while the runtime owns the port.
#[derive(Debug, Clone)]
pub struct FakeClusterKeepAlive {
    state: Arc<Mutex<State>>,
}

impl Default for FakeClusterKeepAlive {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeClusterKeepAlive {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(State {
                calls: Vec::new(),
                active: false,
                accept: true,
            })),
        }
    }

    fn locked(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Whether the port answers `true` (`false` models a refused promotion).
    pub fn set_accept(&self, accept: bool) {
        self.locked().accept = accept;
    }

    /// Every call the runtime made, in order (`true` = hold, `false` =
    /// release).
    pub fn calls(&self) -> Vec<bool> {
        self.locked().calls.clone()
    }

    /// Whether the last accepted state holds the background lifetime.
    pub fn is_active(&self) -> bool {
        self.locked().active
    }
}

impl ClusterKeepAlivePort for FakeClusterKeepAlive {
    fn set_cluster_active(&self, active: bool) -> bool {
        let mut state = self.locked();
        state.calls.push(active);
        if state.accept {
            state.active = active;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_double_records_the_calls_the_state_and_a_refusal() {
        let handle = FakeClusterKeepAlive::new();
        let port = handle.clone();
        assert!(port.set_cluster_active(true));
        assert!(handle.is_active());
        assert!(port.set_cluster_active(false));
        assert!(!handle.is_active());
        handle.set_accept(false);
        assert!(!port.set_cluster_active(true));
        assert!(!handle.is_active());
        assert_eq!(handle.calls(), [true, false, true]);
    }
}
