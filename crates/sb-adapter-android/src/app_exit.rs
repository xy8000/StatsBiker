//! The Android app-exit control (issue 437).
//!
//! [`AndroidAppExit`] is the phone's [`AppExitPort`]: the Android system back
//! press on the root route `home` has no route edge to walk, so the shell asks
//! the platform to leave. The one production bridge
//! ([`crate::jni_bridge::JniAppExit`], Android target only) calls
//! `Probe.leaveApp()` in the phone's `gen/android`
//! (`app/src/main/java/de/xy8000/statsbiker/Probe.kt`), which posts
//! `activity.finish()` on the main thread — Android's own root back.
//!
//! The Kotlin `AppPlugin` of Tauri (`AppPlugin.kt:28-46`) is the reason the
//! shell asks at all instead of the plugin finishing the activity: once a JS
//! listener exists on the `back-button` event the plugin only triggers the
//! event and never navigates or finishes by itself, so the press on `home` is
//! the shell's decision and needs this way out. (The plugin's own `exit`
//! command is not reachable from the page: Tauri's core `app` invoker carries no
//! `exit` command and its permission manifest grants none.)
//!
//! Whether the activity really finishes is proven on the device only (BE-105);
//! over the fake bridge below the crate tests that the port call reaches
//! exactly one Kotlin method and that a refused call is answered `false`, never
//! a panic.

use sb_ports::AppExitPort;

/// What the app-exit control asks of the Android runtime: private to the
/// crate, so the JNI bridge (Android target) and the fake bridge (host tests)
/// implement the same call.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub(crate) trait AppExitBridge {
    /// `Probe.leaveApp()`: post `activity.finish()` on the Android main thread.
    fn leave(&self) -> bool;
}

/// The Android app exit behind [`AppExitPort`] (issue 437). `sb-shell-core`
/// selects it under `cfg(target_os = "android")` only; on every other target
/// there is no Android system back and the laptop path is untouched.
pub struct AndroidAppExit {
    bridge: Box<dyn AppExitBridge + Send + Sync>,
}

impl AndroidAppExit {
    /// The production control: the JNI bridge into the Kotlin `Probe` object
    /// of the phone's `gen/android`.
    #[cfg(target_os = "android")]
    pub fn new() -> Self {
        Self {
            bridge: Box::new(crate::jni_bridge::JniAppExit),
        }
    }

    /// A control over a bridge double: the tests run on the host with no
    /// device and no JNI. Never wired by the shell.
    #[cfg(test)]
    fn with_bridge(bridge: impl AppExitBridge + Send + Sync + 'static) -> Self {
        Self {
            bridge: Box::new(bridge),
        }
    }
}

#[cfg(target_os = "android")]
impl Default for AndroidAppExit {
    fn default() -> Self {
        Self::new()
    }
}

impl AppExitPort for AndroidAppExit {
    fn leave_app(&self) -> bool {
        self.bridge.leave()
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

    impl AppExitBridge for FakeBridge {
        fn leave(&self) -> bool {
            let mut state = self.locked();
            state.calls.push("leave()".to_owned());
            state.accept
        }
    }

    /// Issue 437: `sb-shell-core` shares the app-exit control across its
    /// command threads (`Arc<dyn AppExitPort + Send + Sync>`), so the adapter
    /// type must be `Send + Sync`; this fails to compile otherwise.
    #[test]
    fn the_app_exit_control_is_send_sync_for_the_shell() {
        fn assert_send_sync<T: Send + Sync + 'static>() {}
        assert_send_sync::<AndroidAppExit>();
    }

    #[test]
    fn each_port_call_reaches_the_one_kotlin_method() {
        let bridge = FakeBridge::accepting();
        let control = AndroidAppExit::with_bridge(bridge.clone());

        assert!(control.leave_app());
        assert_eq!(
            bridge.calls(),
            ["leave()"],
            "the leave request must reach the Kotlin activity finish call"
        );
    }

    #[test]
    fn a_refused_bridge_call_is_answered_false_and_never_panics() {
        let bridge = FakeBridge::refusing();
        let control = AndroidAppExit::with_bridge(bridge.clone());
        assert!(!control.leave_app());
        assert_eq!(
            bridge.calls(),
            ["leave()"],
            "a refusal still reaches the bridge once per call"
        );
    }
}
