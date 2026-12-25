//! The ride-recording foreground service double and the recording calls a
//! shell test can read back (BE-100, PLT-22).
//!
//! The shell's `cargo test -p sb-shell-core` suite drives the service calls
//! over this double: a ride start asks for `start_recording`, pause/resume
//! updates the paused state, a ride end stops the service, and nothing is
//! asked before a ride runs.

use std::sync::{Arc, Mutex, MutexGuard};

use sb_ports::RideRecordingPort;

/// One call the shell made to the recording port, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordingCall {
    /// `start_recording` — a ride started.
    Start,
    /// `set_recording_paused(paused)` — `true` = paused, `false` = recording.
    SetPaused(bool),
    /// `stop_recording` — the ride ended.
    Stop,
}

#[derive(Debug, Default)]
struct State {
    calls: Vec<RecordingCall>,
    active: bool,
    paused: bool,
}

/// An in-memory `RideRecordingPort` double: records every call, tracks the
/// active/paused state, and accepts every call (the Android service's own
/// refusals are covered by the adapter's fake-bridge tests). Clones share
/// the same record, so a test keeps a handle while the shell owns the port.
#[derive(Debug, Clone, Default)]
pub struct FakeRideRecording {
    state: Arc<Mutex<State>>,
}

impl FakeRideRecording {
    pub fn new() -> Self {
        Self::default()
    }

    fn locked(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Every call the shell made, in order.
    pub fn calls(&self) -> Vec<RecordingCall> {
        self.locked().calls.clone()
    }

    /// Whether the shell last asked for a running recording service.
    pub fn is_active(&self) -> bool {
        self.locked().active
    }

    /// Whether the last state the shell posted was paused.
    pub fn is_paused(&self) -> bool {
        self.locked().paused
    }
}

impl RideRecordingPort for FakeRideRecording {
    fn start_recording(&self) -> bool {
        let mut state = self.locked();
        state.calls.push(RecordingCall::Start);
        state.active = true;
        state.paused = false;
        true
    }

    fn set_recording_paused(&self, paused: bool) -> bool {
        let mut state = self.locked();
        state.calls.push(RecordingCall::SetPaused(paused));
        state.paused = paused;
        true
    }

    fn stop_recording(&self) -> bool {
        let mut state = self.locked();
        state.calls.push(RecordingCall::Stop);
        state.active = false;
        state.paused = false;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_double_records_the_calls_and_the_ride_state() {
        let handle = FakeRideRecording::new();
        let port = handle.clone();
        assert!(!handle.is_active());
        assert!(port.start_recording());
        assert!(handle.is_active());
        assert!(port.set_recording_paused(true));
        assert!(handle.is_paused());
        assert!(port.stop_recording());
        assert!(!handle.is_active());
        assert_eq!(
            handle.calls(),
            [
                RecordingCall::Start,
                RecordingCall::SetPaused(true),
                RecordingCall::Stop
            ]
        );
    }
}
