//! The Android background foreground-service control (BE-100, PLT-22,
//! CLU-21; issue #694).
//!
//! [`AndroidBackground`] is the phone's one background lifetime behind two
//! ports: [`RideRecordingPort`] for the ride (recording / paused / stopped)
//! and [`ClusterKeepAlivePort`] for the cluster (held while the phone has a
//! paired peer, an open pairing window or a running session). The one
//! production bridge ([`crate::jni_bridge::JniBackground`], Android target
//! only) calls the single static entry `RideRecordingService.applyState(rideState,
//! clusterActive)` of the Kotlin `RideRecordingService` companion object in
//! the phone's `gen/android`
//! (`app/src/main/java/de/xy8000/statsbiker/RideRecordingService.kt`), which
//! derives its notification, channel, wake lock and lifetime from the two
//! roles (D-APK-12 (1), (3), (5), (6)).
//!
//! The adapter keeps the combined `(ride, cluster)` role state and the last
//! state the platform accepted: a repeated state is answered `true` without a
//! JNI call, and a refused call leaves the last accepted state unchanged so
//! the next call retries. The service promotion, the system-off screen, the
//! notification drawer / Active apps appearance and the wake-lock release are
//! exercised on the device only (BE-105); over the fake bridge below the
//! crate tests the combined role mapping and that a refused call is answered
//! `false`, never a panic.

use std::sync::Mutex;

use sb_ports::{ClusterKeepAlivePort, RideRecordingPort};

/// What the background control asks of the Android runtime: private to the
/// crate, so the JNI bridge (Android target) and the fake bridge (host tests)
/// implement the same one call.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub(crate) trait BackgroundBridge {
    /// `RideRecordingService.applyState(rideState, clusterActive)`: apply the
    /// combined role state (0 none / 1 recording / 2 paused and the cluster
    /// hold) and answer whether the platform accepted it.
    fn apply(&self, ride_state: i32, cluster_active: bool) -> bool;
}

/// The ride role word of the combined service state.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RideRole {
    None,
    Recording,
    Paused,
}

impl RideRole {
    /// The word `RideRecordingService.applyState` reads (0 none, 1 recording,
    /// 2 paused).
    fn code(self) -> i32 {
        match self {
            RideRole::None => 0,
            RideRole::Recording => 1,
            RideRole::Paused => 2,
        }
    }
}

/// The two independent roles of the one background service.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Roles {
    ride: RideRole,
    cluster: bool,
}

#[derive(Clone, Copy)]
struct RoleState {
    roles: Roles,
    /// The last combined state the platform accepted; starts idle (the
    /// service is not running when the app starts), so an idle state change
    /// never reaches the bridge.
    last_accepted: Option<(i32, bool)>,
}

/// The Android background foreground service behind [`RideRecordingPort`]
/// and [`ClusterKeepAlivePort`] (BE-100, PLT-22, CLU-21). `sb-shell-core`
/// selects it under `cfg(target_os = "android")` only; on every other target
/// the shell has no service and the laptop path is untouched.
pub struct AndroidBackground {
    bridge: Box<dyn BackgroundBridge + Send + Sync>,
    state: Mutex<RoleState>,
}

impl AndroidBackground {
    /// The production control: the JNI bridge into the Kotlin
    /// `RideRecordingService` companion object of the phone's `gen/android`.
    #[cfg(target_os = "android")]
    pub fn new() -> Self {
        Self::over_bridge(Box::new(crate::jni_bridge::JniBackground))
    }

    /// A control over a bridge double: the tests run on the host with no
    /// device and no JNI. Never wired by the shell.
    #[cfg(any(target_os = "android", test))]
    fn over_bridge(bridge: Box<dyn BackgroundBridge + Send + Sync>) -> Self {
        Self {
            bridge,
            state: Mutex::new(RoleState {
                roles: Roles {
                    ride: RideRole::None,
                    cluster: false,
                },
                last_accepted: Some((0, false)),
            }),
        }
    }

    #[cfg(test)]
    fn with_bridge(bridge: impl BackgroundBridge + Send + Sync + 'static) -> Self {
        Self::over_bridge(Box::new(bridge))
    }

    /// Change one role and push the combined state to the platform: a state
    /// equal to the last accepted one is answered `true` without a call, a
    /// refusal leaves the last accepted state unchanged for the next retry.
    fn update(&self, change: impl FnOnce(&mut Roles)) -> bool {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        change(&mut state.roles);
        let desired = (state.roles.ride.code(), state.roles.cluster);
        if state.last_accepted == Some(desired) {
            return true;
        }
        let accepted = self.bridge.apply(desired.0, desired.1);
        if accepted {
            state.last_accepted = Some(desired);
        }
        accepted
    }
}

#[cfg(target_os = "android")]
impl Default for AndroidBackground {
    fn default() -> Self {
        Self::new()
    }
}

impl RideRecordingPort for AndroidBackground {
    fn start_recording(&self) -> bool {
        self.update(|roles| roles.ride = RideRole::Recording)
    }

    fn set_recording_paused(&self, paused: bool) -> bool {
        self.update(|roles| {
            roles.ride = if paused {
                RideRole::Paused
            } else {
                RideRole::Recording
            };
        })
    }

    fn stop_recording(&self) -> bool {
        self.update(|roles| roles.ride = RideRole::None)
    }
}

impl ClusterKeepAlivePort for AndroidBackground {
    fn set_cluster_active(&self, active: bool) -> bool {
        self.update(|roles| roles.cluster = active)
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

        fn accept(&self, accept: bool) {
            self.locked().accept = accept;
        }
    }

    impl BackgroundBridge for FakeBridge {
        fn apply(&self, ride_state: i32, cluster_active: bool) -> bool {
            let mut state = self.locked();
            state
                .calls
                .push(format!("apply({ride_state}, {cluster_active})"));
            state.accept
        }
    }

    /// BE-100 / #694: `sb-shell-core` shares the background control across
    /// its command threads (`Arc<dyn … + Send + Sync>`), so the adapter type
    /// must be `Send + Sync`; this fails to compile otherwise.
    #[test]
    fn the_background_control_is_send_sync_for_the_shell() {
        fn assert_send_sync<T: Send + Sync + 'static>() {}
        assert_send_sync::<AndroidBackground>();
    }

    #[test]
    fn an_idle_state_change_reaches_no_kotlin_call() {
        let bridge = FakeBridge::accepting();
        let background = AndroidBackground::with_bridge(bridge.clone());
        assert!(background.stop_recording());
        assert!(background.set_cluster_active(false));
        assert!(bridge.calls().is_empty(), "the service starts idle");
    }

    #[test]
    fn the_ride_and_cluster_roles_map_onto_one_combined_state() {
        let bridge = FakeBridge::accepting();
        let background = AndroidBackground::with_bridge(bridge.clone());
        assert!(background.start_recording());
        assert!(background.set_recording_paused(true));
        assert!(background.set_recording_paused(false));
        assert!(background.set_cluster_active(true));
        assert!(background.stop_recording());
        assert!(background.set_cluster_active(false));
        assert_eq!(
            bridge.calls(),
            [
                "apply(1, false)",
                "apply(2, false)",
                "apply(1, false)",
                "apply(1, true)",
                "apply(0, true)",
                "apply(0, false)",
            ]
        );
    }

    #[test]
    fn a_cluster_only_hold_and_a_repeated_state_issue_no_extra_call() {
        let bridge = FakeBridge::accepting();
        let background = AndroidBackground::with_bridge(bridge.clone());
        assert!(background.set_cluster_active(true));
        assert!(background.set_cluster_active(true));
        assert!(background.stop_recording());
        assert!(background.set_cluster_active(false));
        assert_eq!(bridge.calls(), ["apply(0, true)", "apply(0, false)"]);
    }

    #[test]
    fn a_refused_call_is_answered_false_and_retried_on_the_next_call() {
        let bridge = FakeBridge::refusing();
        let background = AndroidBackground::with_bridge(bridge.clone());
        assert!(!background.set_cluster_active(true));
        assert!(!background.start_recording());
        assert_eq!(
            bridge.calls(),
            ["apply(0, true)", "apply(1, true)"],
            "a refusal is retried, never cached as accepted"
        );
        bridge.accept(true);
        assert!(background.set_cluster_active(true));
        assert_eq!(
            bridge.calls(),
            ["apply(0, true)", "apply(1, true)", "apply(1, true)"],
            "the refused states are retried once the platform accepts"
        );
        assert!(background.set_cluster_active(true));
        assert_eq!(bridge.calls().len(), 3, "the state is already accepted");
    }
}
