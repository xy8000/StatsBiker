//! The Android recording foreground service control (BE-100, PLT-22).
//!
//! [`AndroidRecording`] is the phone's [`RideRecordingPort`]: the shell asks
//! it to start the recording foreground service on a ride start, to update
//! the ride state (recording / paused) on a pause or resume, and to stop the
//! service on the ride end. The one production bridge
//! ([`crate::jni_bridge::JniRecording`], Android target only) calls the static
//! methods of the Kotlin `RideRecordingService` companion object in the
//! phone's `gen/android`
//! (`app/src/main/java/de/xy8000/statsbiker/RideRecordingService.kt`), which
//! promotes the service, posts the persistent ride-state notification and
//! holds the partial wake lock (D-APK-12 (1), (3), (5), (6)).
//!
//! The service promotion, the system-off screen, the notification drawer /
//! Active apps appearance and the wake-lock release are exercised on the
//! device only (BE-105); over the fake bridge below the crate tests that each
//! port call reaches exactly one Kotlin method and that a refused call is
//! answered `false`, never a panic.

use sb_ports::RideRecordingPort;

/// What the recording control asks of the Android runtime: private to the
/// crate, so the JNI bridge (Android target) and the fake bridge (host tests)
/// implement the same three calls.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub(crate) trait RecordingBridge {
    /// `RideRecordingService.startRecording()`: start the foreground service
    /// in the recording state (recording notification, partial wake lock).
    fn start(&self) -> bool;

    /// `RideRecordingService.setRecordingState(paused)`: the service stays
    /// alive and the notification names the ride state (`paused` / recording).
    fn set_paused(&self, paused: bool) -> bool;

    /// `RideRecordingService.stopRecording()`: stop the service, remove the
    /// notification and release the wake lock.
    fn stop(&self) -> bool;
}

/// The Android recording foreground service behind [`RideRecordingPort`]
/// (BE-100, PLT-22). `sb-shell-core` selects it under
/// `cfg(target_os = "android")` only; on every other target the shell has no
/// service and the laptop path is untouched.
pub struct AndroidRecording {
    bridge: Box<dyn RecordingBridge + Send + Sync>,
}

impl AndroidRecording {
    /// The production control: the JNI bridge into the Kotlin
    /// `RideRecordingService` companion object of the phone's `gen/android`.
    #[cfg(target_os = "android")]
    pub fn new() -> Self {
        Self {
            bridge: Box::new(crate::jni_bridge::JniRecording),
        }
    }

    /// A control over a bridge double: the tests run on the host with no
    /// device and no JNI. Never wired by the shell.
    #[cfg(test)]
    fn with_bridge(bridge: impl RecordingBridge + Send + Sync + 'static) -> Self {
        Self {
            bridge: Box::new(bridge),
        }
    }
}

#[cfg(target_os = "android")]
impl Default for AndroidRecording {
    fn default() -> Self {
        Self::new()
    }
}

impl RideRecordingPort for AndroidRecording {
    fn start_recording(&self) -> bool {
        self.bridge.start()
    }

    fn set_recording_paused(&self, paused: bool) -> bool {
        self.bridge.set_paused(paused)
    }

    fn stop_recording(&self) -> bool {
        self.bridge.stop()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex, MutexGuard};

    /// What the fake bridge recorded and whether it refuses the next call.
    struct FakeState {
        calls: Vec<String>,
        accept: bool,
    }

    #[derive(Clone)]
    struct FakeBridge {
        state: Arc<Mutex<FakeState>>,
    }

    impl FakeBridge {
        fn accepting() -> Self {
            Self {
                state: Arc::new(Mutex::new(FakeState {
                    calls: Vec::new(),
                    accept: true,
                })),
            }
        }

        fn refusing() -> Self {
            let bridge = Self::accepting();
            bridge.locked().accept = false;
            bridge
        }

        fn locked(&self) -> MutexGuard<'_, FakeState> {
            self.state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        }

        fn calls(&self) -> Vec<String> {
            self.locked().calls.clone()
        }
    }

    impl RecordingBridge for FakeBridge {
        fn start(&self) -> bool {
            let mut state = self.locked();
            state.calls.push("start".to_owned());
            state.accept
        }

        fn set_paused(&self, paused: bool) -> bool {
            let mut state = self.locked();
            state.calls.push(format!("set_paused({paused})"));
            state.accept
        }

        fn stop(&self) -> bool {
            let mut state = self.locked();
            state.calls.push("stop".to_owned());
            state.accept
        }
    }

    /// BE-100: `sb-shell-core` shares the recording control across its
    /// command threads (`Arc<dyn RideRecordingPort + Send + Sync>`), so the
    /// adapter type must be `Send + Sync`; this fails to compile otherwise.
    #[test]
    fn the_recording_control_is_send_sync_for_the_shell() {
        fn assert_send_sync<T: Send + Sync + 'static>() {}
        assert_send_sync::<AndroidRecording>();
    }

    #[test]
    fn each_port_call_reaches_exactly_one_kotlin_method() {
        let bridge = FakeBridge::accepting();
        let recording = AndroidRecording::with_bridge(bridge.clone());

        assert!(recording.start_recording());
        assert!(recording.set_recording_paused(true));
        assert!(recording.set_recording_paused(false));
        assert!(recording.stop_recording());
        assert_eq!(
            bridge.calls(),
            ["start", "set_paused(true)", "set_paused(false)", "stop"]
        );
    }

    #[test]
    fn a_refused_bridge_call_is_answered_false_and_never_panics() {
        let bridge = FakeBridge::refusing();
        let recording = AndroidRecording::with_bridge(bridge.clone());
        assert!(!recording.start_recording());
        assert!(!recording.set_recording_paused(true));
        assert!(!recording.stop_recording());
        assert_eq!(
            bridge.calls(),
            ["start", "set_paused(true)", "stop"],
            "a refusal still reaches the bridge once per call"
        );
    }
}
