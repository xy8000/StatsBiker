//! The OS radio-suspension signal port (BE-104, PLT-22, DEV-06, D-APK-12 (7)).
//!
//! The phone's OS reports when it suspends the radio stack or takes the app
//! out of the foreground; the shell answers those signals by forwarding them
//! to the core's `note_os_suspended` / `note_os_resumed` — the `os_suspended`
//! gap cause of DEV-06 and the standing `Radio suspended` notice of PLT-22
//! (D-APK-12 (7): no new screen, no new frame). On Android the
//! `sb-adapter-android` bridge receives `BluetoothAdapter.ACTION_STATE_CHANGED`
//! and the activity's `onStop`/`onResume` in the Kotlin `Radio` object and
//! calls the registered [`RadioSignalSink`]; on the laptop nothing reports a
//! suspended radio yet (ADR-0013), so nothing is ever forwarded.
//!
//! Like [`crate::RideRecordingPort`] and [`crate::ScreenAwakePort`] the port
//! is deliberately small: no domain types, no serde, no runtime — an
//! implementation is a global the adapter pushes into, and a test drives the
//! same enum without a device.

/// One OS signal about the radio stack and the app's foreground state
/// (BE-104, PLT-22, DEV-06).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsRadioSignal {
    /// The OS suspended the radio stack mid-ride: Bluetooth was turned off
    /// (`BluetoothAdapter.STATE_OFF` / `STATE_TURNING_OFF`), or the activity
    /// came back from a background/screen-off window in which the ride's
    /// sources stayed silent. The shell forwards it to the core's
    /// `note_os_suspended` — the `os_suspended` gap cause and the standing
    /// `Radio suspended` notice.
    Suspended,
    /// The radio is back: Bluetooth is on (`BluetoothAdapter.STATE_ON`), or
    /// a sample arrived again. The shell forwards it to the core's
    /// `note_os_resumed` — the standing notice resolves.
    Resumed,
    /// The activity left the foreground (`MainActivity.onStop`): the shell
    /// remembers the ride's sample count so the resume can tell whether the
    /// sources went silent while the app was away.
    Background,
    /// The activity came back (`MainActivity.onResume`) after `away_ms` in the
    /// background: the shell states the suspension when the ride's sources
    /// stayed silent through the whole away window.
    Foreground { away_ms: u64 },
}

/// The shell's receiver of the OS radio signals (BE-104, PLT-22): the phone's
/// bridge forwards each signal to whatever the shell registered; the shell
/// implements it over its session lane, so a signal from the OS threads never
/// blocks the Android main thread.
pub trait RadioSignalSink: Send + Sync {
    /// Forward one OS signal to the shell. Never blocks on the ride.
    fn forward(&self, signal: OsRadioSignal);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// A sink implemented by a `Vec` (rule 2: no device needed to exercise the
    /// port).
    #[derive(Clone, Default)]
    struct RecordingSink(Arc<Mutex<Vec<OsRadioSignal>>>);

    impl RadioSignalSink for RecordingSink {
        fn forward(&self, signal: OsRadioSignal) {
            self.0
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(signal);
        }
    }

    #[test]
    fn the_sink_receives_every_signal_in_order_and_carries_the_away_window() {
        let sink = RecordingSink::default();
        let port: &dyn RadioSignalSink = &sink;
        port.forward(OsRadioSignal::Suspended);
        port.forward(OsRadioSignal::Resumed);
        port.forward(OsRadioSignal::Background);
        port.forward(OsRadioSignal::Foreground { away_ms: 12_000 });
        port.forward(OsRadioSignal::Foreground { away_ms: 0 });
        assert_eq!(
            *sink
                .0
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
            [
                OsRadioSignal::Suspended,
                OsRadioSignal::Resumed,
                OsRadioSignal::Background,
                OsRadioSignal::Foreground { away_ms: 12_000 },
                OsRadioSignal::Foreground { away_ms: 0 },
            ]
        );
    }
}
