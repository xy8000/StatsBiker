//! The app-exit double and the leave requests a shell test can read back
//! (issue 437).
//!
//! The shell's `cargo test -p sb-shell-core` suite drives `leave_app` over
//! this double: every `leave_app()` call records one request and answers
//! whether the double accepts it (accepting unless a test scripts a refusal).

use std::sync::{Arc, Mutex, MutexGuard};

use sb_ports::AppExitPort;

#[derive(Debug)]
struct State {
    calls: usize,
    accept: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            calls: 0,
            accept: true,
        }
    }
}

/// An in-memory `AppExitPort` double: records every `leave_app()` request.
/// Clones share the same record, so a test keeps a handle while the shell owns
/// the port.
#[derive(Debug, Clone, Default)]
pub struct FakeAppExit {
    state: Arc<Mutex<State>>,
}

impl FakeAppExit {
    pub fn new() -> Self {
        Self::default()
    }

    fn locked(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Refuse every leave request from here on (the platform said no).
    pub fn refuse(&self) {
        self.locked().accept = false;
    }

    /// How many `leave_app()` requests the shell made, in order.
    pub fn calls(&self) -> usize {
        self.locked().calls
    }
}

impl AppExitPort for FakeAppExit {
    fn leave_app(&self) -> bool {
        let mut state = self.locked();
        state.calls += 1;
        state.accept
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_double_records_the_requests_and_can_refuse() {
        let handle = FakeAppExit::new();
        let port = handle.clone();
        assert_eq!(handle.calls(), 0);
        assert!(port.leave_app());
        assert_eq!(handle.calls(), 1);
        handle.refuse();
        assert!(!port.leave_app());
        assert_eq!(handle.calls(), 2, "a refusal is still a request");
    }
}
