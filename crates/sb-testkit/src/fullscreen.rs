//! The desktop-window fullscreen double and the requests a shell test can read
//! back (issue 658).
//!
//! The shell's `cargo test -p sb-shell-core` suite drives
//! `Shell::set_fullscreen` over this double: every request records the
//! `fullscreen` argument the shell forwarded and answers whether the window
//! accepts it (accepting unless a test scripts a refusal).

use std::sync::{Arc, Mutex, MutexGuard};

use sb_ports::FullscreenPort;

#[derive(Debug)]
struct State {
    calls: Vec<bool>,
    fullscreen: bool,
    accept: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            calls: Vec::new(),
            fullscreen: false,
            accept: true,
        }
    }
}

/// An in-memory `FullscreenPort` double: records every `set_fullscreen`
/// request and the last accepted fullscreen state. Clones share the same
/// record, so a test keeps a handle while the shell is handed the port for the
/// call.
#[derive(Debug, Clone, Default)]
pub struct FakeFullscreen {
    state: Arc<Mutex<State>>,
}

impl FakeFullscreen {
    pub fn new() -> Self {
        Self::default()
    }

    fn locked(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Refuse every fullscreen request from here on (the window said no).
    pub fn refuse(&self) {
        self.locked().accept = false;
    }

    /// Every `set_fullscreen(fullscreen)` request the shell made, in order.
    pub fn calls(&self) -> Vec<bool> {
        self.locked().calls.clone()
    }

    /// Whether the last accepted request put the window into fullscreen.
    pub fn is_fullscreen(&self) -> bool {
        self.locked().fullscreen
    }
}

impl FullscreenPort for FakeFullscreen {
    fn set_fullscreen(&self, fullscreen: bool) -> bool {
        let mut state = self.locked();
        state.calls.push(fullscreen);
        if state.accept {
            state.fullscreen = fullscreen;
        }
        state.accept
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_double_records_the_requests_and_can_refuse() {
        let handle = FakeFullscreen::new();
        assert!(!handle.is_fullscreen());
        assert!(handle.set_fullscreen(true));
        assert!(handle.is_fullscreen());
        assert!(handle.set_fullscreen(false));
        assert!(!handle.is_fullscreen());
        handle.refuse();
        assert!(!handle.set_fullscreen(true), "a refusal is still a request");
        assert_eq!(handle.calls(), [true, false, true]);
        assert!(!handle.is_fullscreen(), "a refusal leaves the state alone");
    }
}
