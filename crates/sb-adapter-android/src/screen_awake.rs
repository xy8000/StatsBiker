//! The Android screen-awake control (BE-101, PLT-22).
//!
//! [`AndroidScreenAwake`] is the phone's [`ScreenAwakePort`]: the phone shell
//! asks it to keep the display awake while the workout screen is visible and
//! to let it sleep normally again when the screen leaves. The one production
//! bridge ([`crate::jni_bridge::JniScreenAwake`], Android target only) calls
//! `Probe.setScreenAwake(awake)` in the phone's `gen/android`
//! (`app/src/main/java/de/xy8000/statsbiker/Probe.kt`), which sets or clears
//! `WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON` on the running activity's
//! window (D-APK-12 (4): "This flag may only be set in an activity, never in a
//! service"; it holds "as long as this window is visible to the user" and the
//! system lets the screen turn off normally once the app is in the background,
//! so the shell clears nothing on background).
//!
//! Whether the display actually stays on is proven on the device only
//! (BE-105); over the fake bridge below the crate tests that each port call
//! reaches exactly one Kotlin method and that a refused call is answered
//! `false`, never a panic.

use sb_ports::ScreenAwakePort;

/// What the screen-awake control asks of the Android runtime: private to the
/// crate, so the JNI bridge (Android target) and the fake bridge (host tests)
/// implement the same call.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub(crate) trait ScreenAwakeBridge {
    /// `Probe.setScreenAwake(awake)`: `window.addFlags(FLAG_KEEP_SCREEN_ON)`
    /// when `awake`, `window.clearFlags(FLAG_KEEP_SCREEN_ON)` otherwise.
    fn set_awake(&self, awake: bool) -> bool;
}

/// The Android screen-awake flag behind [`ScreenAwakePort`] (BE-101, PLT-22).
/// `sb-shell-core` selects it under `cfg(target_os = "android")` only; the
/// Linux laptop has its own control over the desktop session's D-Bus
/// inhibition (`sb-shell-core`'s `screen_awake.rs`, issue 659) and every other
/// target keeps the no-op.
pub struct AndroidScreenAwake {
    bridge: Box<dyn ScreenAwakeBridge + Send + Sync>,
}

impl AndroidScreenAwake {
    /// The production control: the JNI bridge into the Kotlin `Probe` object
    /// of the phone's `gen/android`.
    #[cfg(target_os = "android")]
    pub fn new() -> Self {
        Self {
            bridge: Box::new(crate::jni_bridge::JniScreenAwake),
        }
    }

    /// A control over a bridge double: the tests run on the host with no
    /// device and no JNI. Never wired by the shell.
    #[cfg(test)]
    fn with_bridge(bridge: impl ScreenAwakeBridge + Send + Sync + 'static) -> Self {
        Self {
            bridge: Box::new(bridge),
        }
    }
}

#[cfg(target_os = "android")]
impl Default for AndroidScreenAwake {
    fn default() -> Self {
        Self::new()
    }
}

impl ScreenAwakePort for AndroidScreenAwake {
    fn set_screen_awake(&self, awake: bool) -> bool {
        self.bridge.set_awake(awake)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex, MutexGuard};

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

    impl ScreenAwakeBridge for FakeBridge {
        fn set_awake(&self, awake: bool) -> bool {
            let mut state = self.locked();
            state.calls.push(format!("set_awake({awake})"));
            state.accept
        }
    }

    /// BE-101: `sb-shell-core` shares the screen-awake control across its
    /// command threads (`Arc<dyn ScreenAwakePort + Send + Sync>`), so the
    /// adapter type must be `Send + Sync`; this fails to compile otherwise.
    #[test]
    fn the_screen_awake_control_is_send_sync_for_the_shell() {
        fn assert_send_sync<T: Send + Sync + 'static>() {}
        assert_send_sync::<AndroidScreenAwake>();
    }

    #[test]
    fn each_port_call_reaches_the_one_kotlin_method_with_the_argument() {
        let bridge = FakeBridge::accepting();
        let control = AndroidScreenAwake::with_bridge(bridge.clone());

        assert!(control.set_screen_awake(true));
        assert!(control.set_screen_awake(false));
        assert_eq!(
            bridge.calls(),
            ["set_awake(true)", "set_awake(false)"],
            "the awake flag must reach the Kotlin window flag call"
        );
    }

    #[test]
    fn a_refused_bridge_call_is_answered_false_and_never_panics() {
        let bridge = FakeBridge::refusing();
        let control = AndroidScreenAwake::with_bridge(bridge.clone());
        assert!(!control.set_screen_awake(true));
        assert!(!control.set_screen_awake(false));
        assert_eq!(
            bridge.calls(),
            ["set_awake(true)", "set_awake(false)"],
            "a refusal still reaches the bridge once per call"
        );
    }
}
