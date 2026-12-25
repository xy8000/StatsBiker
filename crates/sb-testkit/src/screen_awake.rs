//! The screen-awake double and the flag requests a shell test can read back
//! (BE-101, PLT-22).
//!
//! The shell's `cargo test -p sb-shell-core` suite drives the screen-awake
//! control over this double: `set_screen_awake(true)` and `set_screen_awake(false)`
//! record the exact flag request the shell forwarded.

use std::sync::{Arc, Mutex, MutexGuard};

use sb_ports::ScreenAwakePort;

#[derive(Debug, Default)]
struct State {
    calls: Vec<bool>,
    awake: bool,
}

/// An in-memory `ScreenAwakePort` double: records every call and the last
/// awake state. Clones share the same record, so a test keeps a handle while
/// the shell owns the port.
#[derive(Debug, Clone, Default)]
pub struct FakeScreenAwake {
    state: Arc<Mutex<State>>,
}

impl FakeScreenAwake {
    pub fn new() -> Self {
        Self::default()
    }

    fn locked(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Every `set_screen_awake(awake)` request the shell made, in order.
    pub fn calls(&self) -> Vec<bool> {
        self.locked().calls.clone()
    }

    /// Whether the last flag request kept the display awake.
    pub fn is_awake(&self) -> bool {
        self.locked().awake
    }
}

impl ScreenAwakePort for FakeScreenAwake {
    fn set_screen_awake(&self, awake: bool) -> bool {
        let mut state = self.locked();
        state.calls.push(awake);
        state.awake = awake;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_double_records_the_requests_and_the_awake_state() {
        let handle = FakeScreenAwake::new();
        let port = handle.clone();
        assert!(!handle.is_awake());
        assert!(port.set_screen_awake(true));
        assert!(handle.is_awake());
        assert!(port.set_screen_awake(false));
        assert!(!handle.is_awake());
        assert_eq!(handle.calls(), [true, false]);
    }
}
