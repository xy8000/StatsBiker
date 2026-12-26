//! The Android OS radio-signal bridge (BE-104, PLT-22, DEV-06, D-APK-12 (7)).
//!
//! This module is the phone's half of the suspended-radio statement: the
//! Kotlin `Radio` object of the phone's `gen/android`
//! (`app/src/main/java/de/xy8000/statsbiker/Radio.kt`) reports the OS signals
//! over JNI — `BluetoothAdapter.ACTION_STATE_CHANGED` with `STATE_OFF` /
//! `STATE_TURNING_OFF` (the stack is suspended) and `STATE_ON` (it is back),
//! and the activity's `onStop` / `onResume` with the time spent in the
//! background — and [`deliver_word`] maps each one onto
//! [`sb_ports::OsRadioSignal`] and forwards it to the [`RadioSignalSink`] the
//! shell registered (`sb-shell-core` forwards it to the core's
//! `note_os_suspended` / `note_os_resumed`: the `os_suspended` gap cause and
//! the standing `Radio suspended` notice).
//!
//! The Kotlin → Rust direction is one exported JNI function
//! (`Java_de_xy8000_statsbiker_Radio_nativeSignal`, in `jni_bridge.rs`). The
//! mapping of the signal word and the away duration onto [`OsRadioSignal`] is
//! unit-tested on the host over a fake sink; that a real Bluetooth state
//! change reaches the screen is proven on the device only (BE-105).

use std::sync::{Arc, Mutex};

use sb_ports::{OsRadioSignal, RadioSignalSink};

/// `Radio.kt`'s signal words: Bluetooth off / turning off — the OS suspended
/// the radio stack.
pub const SIGNAL_SUSPENDED: i32 = 0;
/// Bluetooth on again — the stack is back.
pub const SIGNAL_RESUMED: i32 = 1;
/// The activity left the foreground (`onStop`).
pub const SIGNAL_BACKGROUND: i32 = 2;
/// The activity came back (`onResume`) after `awayMs` in the background.
pub const SIGNAL_FOREGROUND: i32 = 3;

/// The sink the shell registered (one shell per process): the JNI callback
/// looks it up here and forwards the mapped signal.
static SINK: Mutex<Option<Arc<dyn RadioSignalSink>>> = Mutex::new(None);

/// Map the Kotlin `nativeSignal(signal, awayMs)` call onto the port's
/// [`OsRadioSignal`]. An unknown word is `None` — a newer Kotlin side is
/// ignored, never guessed as a suspension or a resume; a negative away
/// duration is clamped to 0.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub fn signal_from_word(word: i32, away_ms: i64) -> Option<OsRadioSignal> {
    match word {
        SIGNAL_SUSPENDED => Some(OsRadioSignal::Suspended),
        SIGNAL_RESUMED => Some(OsRadioSignal::Resumed),
        SIGNAL_BACKGROUND => Some(OsRadioSignal::Background),
        SIGNAL_FOREGROUND => Some(OsRadioSignal::Foreground {
            away_ms: u64::try_from(away_ms).unwrap_or(0),
        }),
        _ => None,
    }
}

/// Forward one mapped signal to the registered sink. No sink (no shell yet),
/// an unknown word or a poisoned lock is a no-op: the OS signal must never
/// crash the Kotlin thread that reported it.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub fn deliver(signal: OsRadioSignal) {
    let sink = SINK
        .lock()
        .ok()
        .and_then(|slot: std::sync::MutexGuard<'_, Option<Arc<dyn RadioSignalSink>>>| slot.clone());
    if let Some(sink) = sink {
        sink.forward(signal);
    }
}

/// Map one `Radio.nativeSignal(signal, awayMs)` call and forward it to the
/// registered sink. An unknown signal word forwards nothing.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub fn deliver_word(word: i32, away_ms: i64) {
    if let Some(signal) = signal_from_word(word, away_ms) {
        deliver(signal);
    }
}

/// The shell registers its sink here (called once from `Shell::build` on
/// Android, BE-104): the bridge forwards each OS signal to it. A second call
/// replaces the sink.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub fn install_sink(sink: Arc<dyn RadioSignalSink>) {
    *SINK.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(sink);
}

/// Keeps the exported JNI entry point (`Java_de_xy8000_statsbiker_Radio_nativeSignal`)
/// linked into the app's cdylib: the JVM resolves the symbol by name and no
/// Rust code calls it. Kotlin calls it from `Radio.kt`; this reference
/// initialises nothing.
#[cfg(target_os = "android")]
pub fn bind_jni() {
    let entry: extern "system" fn(
        jni::EnvUnowned<'_>,
        jni::objects::JObject<'_>,
        jni::sys::jint,
        jni::sys::jlong,
    ) = crate::jni_bridge::Java_de_xy8000_statsbiker_Radio_nativeSignal;
    std::hint::black_box(entry as *const ());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sink that records every signal forwarded to it.
    #[derive(Clone, Default)]
    struct FakeSink(Arc<Mutex<Vec<OsRadioSignal>>>);

    impl FakeSink {
        fn signals(&self) -> Vec<OsRadioSignal> {
            self.0
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone()
        }
    }

    impl RadioSignalSink for FakeSink {
        fn forward(&self, signal: OsRadioSignal) {
            self.0
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(signal);
        }
    }

    /// BE-104 (PLT-22, DEV-06, D-APK-12 (7)): the Kotlin signal words map onto
    /// the port's `OsRadioSignal` — `STATE_OFF`/`STATE_TURNING_OFF` →
    /// `Suspended`, `STATE_ON` → `Resumed`, `onStop` → `Background`,
    /// `onResume` + `away_ms` → `Foreground` — and an unknown word is never
    /// guessed. One test drives the process-wide sink so it never races.
    #[test]
    fn the_signal_words_map_to_the_os_radio_signal_and_reach_the_registered_sink() {
        assert_eq!(
            signal_from_word(SIGNAL_SUSPENDED, 0),
            Some(OsRadioSignal::Suspended)
        );
        assert_eq!(
            signal_from_word(SIGNAL_RESUMED, 0),
            Some(OsRadioSignal::Resumed)
        );
        assert_eq!(
            signal_from_word(SIGNAL_BACKGROUND, 0),
            Some(OsRadioSignal::Background)
        );
        assert_eq!(
            signal_from_word(SIGNAL_FOREGROUND, 12_000),
            Some(OsRadioSignal::Foreground { away_ms: 12_000 })
        );
        assert_eq!(
            signal_from_word(SIGNAL_FOREGROUND, -5),
            Some(OsRadioSignal::Foreground { away_ms: 0 }),
            "a negative away window is clamped to 0"
        );
        assert_eq!(signal_from_word(99, 0), None, "an unknown word is ignored");
        assert_eq!(signal_from_word(-1, 0), None);

        // Nothing registered yet: the signal is dropped, never a panic.
        deliver_word(SIGNAL_SUSPENDED, 0);

        let sink = FakeSink::default();
        install_sink(Arc::new(sink.clone()));
        deliver_word(SIGNAL_SUSPENDED, 0);
        deliver_word(SIGNAL_RESUMED, 0);
        deliver_word(SIGNAL_BACKGROUND, 0);
        deliver_word(SIGNAL_FOREGROUND, 2_500);
        deliver_word(99, 3_000);
        assert_eq!(
            sink.signals(),
            [
                OsRadioSignal::Suspended,
                OsRadioSignal::Resumed,
                OsRadioSignal::Background,
                OsRadioSignal::Foreground { away_ms: 2_500 },
            ],
            "every known word reaches the shell's sink once, the unknown word nothing"
        );

        // A second registration replaces the sink: the first hears nothing
        // more.
        let replacement = FakeSink::default();
        install_sink(Arc::new(replacement.clone()));
        deliver_word(SIGNAL_SUSPENDED, 0);
        assert_eq!(replacement.signals(), [OsRadioSignal::Suspended]);
        assert_eq!(
            sink.signals().len(),
            4,
            "the replaced sink receives no further signals"
        );

        // Leave no sink behind for other tests in this crate.
        *SINK.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
    }
}
