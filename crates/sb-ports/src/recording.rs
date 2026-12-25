//! The ride-recording foreground service control port (BE-100, PLT-22).
//!
//! The shell owns the ride state (running / paused / finished) and asks the
//! platform to keep the recording alive while the screen is off: on Android
//! the `RideRecordingService` foreground service with its persistent
//! ride-state notification and the partial wake lock (D-APK-12 (3)),
//! implemented in `sb-adapter-android` over JNI into the phone's Kotlin
//! `RideRecordingService` (`gen/android/app/src/main/java/de/xy8000/statsbiker/
//! RideRecordingService.kt`). The laptop has no service: the default
//! implementation answers `false` and changes nothing (the laptop path is
//! untouched, PLT-22 is the phone's with the screen off).
//!
//! The port is deliberately small: no domain types, no copy and no error
//! channel — the ride must never fail because the OS refused to promote the
//! service (the ride still records in the foreground and the capability
//! matrix says background recording is off, PLT-12). Each method answers
//! whether the platform accepted the state change.

/// The platform's recording foreground service (BE-100, PLT-22).
pub trait RideRecordingPort {
    /// A ride started: promote the recording service with the notification in
    /// the recording state and hold the partial wake lock. `false` when the
    /// platform has no service, the runtime prerequisite is missing or the
    /// service refused to promote (the ride keeps recording in the
    /// foreground).
    fn start_recording(&self) -> bool;

    /// The ride was paused or resumed: the service stays alive and the
    /// notification names the new ride state (`paused` / recording).
    fn set_recording_paused(&self, paused: bool) -> bool;

    /// The ride ended: stop the service, remove the notification and release
    /// the partial wake lock.
    fn stop_recording(&self) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A port implementation with the port's default shape answers false —
    /// the platform with no foreground service changes nothing.
    struct NoService;

    impl RideRecordingPort for NoService {
        fn start_recording(&self) -> bool {
            false
        }

        fn set_recording_paused(&self, _paused: bool) -> bool {
            false
        }

        fn stop_recording(&self) -> bool {
            false
        }
    }

    #[test]
    fn a_platform_without_a_service_refuses_every_state_change() {
        let port = NoService;
        assert!(!port.start_recording());
        assert!(!port.set_recording_paused(true));
        assert!(!port.set_recording_paused(false));
        assert!(!port.stop_recording());
    }
}
