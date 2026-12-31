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

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use sb_ports::{
    ClusterKeepAlivePort, LiveNotificationPort, NotificationRole, RideNotification,
    RideRecordingPort,
};

use crate::notifications::NotificationBridge;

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
    notifications: Box<dyn NotificationBridge + Send + Sync>,
    channel_name: String,
    channel_description: String,
    channel_configured: AtomicBool,
    state: Mutex<RoleState>,
    /// The last live notification the platform accepted per role (issue
    /// #699): an identical snapshot is answered `true` without a JNI call, a
    /// refused call leaves the last accepted entry unchanged for the retry.
    last_notifications: Mutex<HashMap<NotificationRole, RideNotification>>,
}

impl AndroidBackground {
    /// The production control: the JNI bridges into the Kotlin
    /// `RideRecordingService` companion object of the phone's `gen/android`.
    /// The channel copy is the Rust-rendered Design copy from `sb-app`.
    #[cfg(target_os = "android")]
    pub fn new(channel_name: &str, channel_description: &str) -> Self {
        Self::over_bridges(
            Box::new(crate::jni_bridge::JniBackground),
            Box::new(crate::jni_bridge::JniNotifications),
            channel_name,
            channel_description,
        )
    }

    /// A control over bridge doubles: the tests run on the host with no
    /// device and no JNI. Never wired by the shell.
    #[cfg(any(target_os = "android", test))]
    fn over_bridges(
        bridge: Box<dyn BackgroundBridge + Send + Sync>,
        notifications: Box<dyn NotificationBridge + Send + Sync>,
        channel_name: &str,
        channel_description: &str,
    ) -> Self {
        Self {
            bridge,
            notifications,
            channel_name: channel_name.to_owned(),
            channel_description: channel_description.to_owned(),
            channel_configured: AtomicBool::new(false),
            state: Mutex::new(RoleState {
                roles: Roles {
                    ride: RideRole::None,
                    cluster: false,
                },
                last_accepted: Some((0, false)),
            }),
            last_notifications: Mutex::new(HashMap::new()),
        }
    }

    #[cfg(test)]
    fn with_bridge(bridge: impl BackgroundBridge + Send + Sync + 'static) -> Self {
        Self::over_bridges(
            Box::new(bridge),
            Box::new(silent_notifications()),
            "Live ride",
            "Live values and pause while a ride runs — on this phone or in the cluster",
        )
    }

    #[cfg(test)]
    fn with_notification_bridge(
        bridge: impl BackgroundBridge + Send + Sync + 'static,
        notifications: impl NotificationBridge + Send + Sync + 'static,
    ) -> Self {
        Self::over_bridges(
            Box::new(bridge),
            Box::new(notifications),
            "Live ride",
            "Live values and pause while a ride runs — on this phone or in the cluster",
        )
    }

    /// Create or rename the one channel before the first post: once per
    /// adapter instance, retried while the platform refuses.
    fn ensure_channel(&self) -> bool {
        if self.channel_configured.load(Ordering::SeqCst) {
            return true;
        }
        if self
            .notifications
            .configure_channel(&self.channel_name, &self.channel_description)
        {
            self.channel_configured.store(true, Ordering::SeqCst);
            return true;
        }
        false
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
        Self::new(
            "Live ride",
            "Live values and pause while a ride runs — on this phone or in the cluster",
        )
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

impl LiveNotificationPort for AndroidBackground {
    fn set_live_notification(
        &self,
        role: NotificationRole,
        notification: Option<&RideNotification>,
    ) -> bool {
        let desired = notification.cloned();
        let mut last = self
            .last_notifications
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if last.get(&role).cloned() == desired {
            return true;
        }
        let accepted = match &desired {
            Some(notification) => {
                self.ensure_channel() && self.notifications.show(role, notification)
            }
            None => self.notifications.clear(role),
        };
        if accepted {
            match desired {
                Some(notification) => {
                    last.insert(role, notification);
                }
                None => {
                    last.remove(&role);
                }
            }
        }
        accepted
    }
}

/// A notification bridge that accepts everything and posts nothing (the
/// background-only tests of the combined roles, issue #694).
#[cfg(test)]
fn silent_notifications() -> impl NotificationBridge + Send + Sync + 'static {
    struct Silent;
    impl NotificationBridge for Silent {
        fn configure_channel(&self, _name: &str, _description: &str) -> bool {
            true
        }
        fn show(&self, _role: NotificationRole, _notification: &RideNotification) -> bool {
            true
        }
        fn clear(&self, _role: NotificationRole) -> bool {
            true
        }
    }
    Silent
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

    /// A notification bridge double recording every call and whether the
    /// platform accepts (issue #699).
    struct FakeNotifications {
        calls: Arc<Mutex<Vec<String>>>,
        accept: bool,
    }

    impl FakeNotifications {
        fn accepting() -> Self {
            Self {
                calls: Arc::new(Mutex::new(Vec::new())),
                accept: true,
            }
        }

        fn calls(&self) -> Vec<String> {
            self.calls
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone()
        }
    }

    impl NotificationBridge for FakeNotifications {
        fn configure_channel(&self, name: &str, description: &str) -> bool {
            self.calls
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(format!("configure({name}|{description})"));
            self.accept
        }

        fn show(&self, role: NotificationRole, notification: &RideNotification) -> bool {
            self.calls
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(format!("show({}, {})", role.word(), notification.title));
            self.accept
        }

        fn clear(&self, role: NotificationRole) -> bool {
            self.calls
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(format!("clear({})", role.word()));
            self.accept
        }
    }

    fn sample_notification(title: &str) -> RideNotification {
        RideNotification {
            title: title.to_owned(),
            text: "245 W of 258 W · 2:31 left".to_owned(),
            ..Default::default()
        }
    }

    /// PLT-22 (#699): the channel is configured once before the first post,
    /// an identical snapshot twice makes one JNI call, a changed snapshot a
    /// second, the roles are tracked separately, and a clear after none makes
    /// no call.
    #[test]
    fn identical_snapshots_make_one_bridge_call_and_roles_are_separate() {
        let notifications = FakeNotifications::accepting();
        let calls = Arc::clone(&notifications.calls);
        let background = AndroidBackground::with_notification_bridge(
            FakeBridge::accepting(),
            FakeNotifications {
                calls,
                accept: true,
            },
        );
        assert!(
            background.set_live_notification(NotificationRole::Owner, None),
            "a clear with nothing posted answers true without a call"
        );
        assert!(notifications_calls(&notifications).is_empty());

        let running = sample_notification("Riding · Sweet Spot");
        assert!(background.set_live_notification(NotificationRole::Owner, Some(&running)));
        assert!(background.set_live_notification(NotificationRole::Owner, Some(&running)));
        let paused = sample_notification("Paused · Sweet Spot");
        assert!(background.set_live_notification(NotificationRole::Owner, Some(&paused)));
        assert!(background.set_live_notification(NotificationRole::Mirror, Some(&running)));
        assert!(background.set_live_notification(NotificationRole::Owner, None));
        assert!(background.set_live_notification(NotificationRole::Owner, None));
        assert!(background.set_live_notification(NotificationRole::Mirror, None));
        assert_eq!(
            notifications_calls(&notifications),
            [
                "configure(Live ride|Live values and pause while a ride runs — on this phone or in the cluster)",
                "show(owner, Riding · Sweet Spot)",
                "show(owner, Paused · Sweet Spot)",
                "show(mirror, Riding · Sweet Spot)",
                "clear(owner)",
                "clear(mirror)",
            ]
        );
    }

    fn notifications_calls(notifications: &FakeNotifications) -> Vec<String> {
        notifications.calls()
    }

    /// PLT-22 (#699): a refused bridge answers `false`, leaves the last
    /// accepted snapshot unchanged, and is retried on the next call.
    #[test]
    fn a_refused_notification_call_is_retried_without_caching() {
        let notifications = FakeNotifications {
            calls: Arc::new(Mutex::new(Vec::new())),
            accept: false,
        };
        // The channel refusal comes first and is retried with the post.
        let calls = Arc::clone(&notifications.calls);
        let background = AndroidBackground::with_notification_bridge(
            FakeBridge::accepting(),
            FakeNotifications {
                calls,
                accept: false,
            },
        );
        let running = sample_notification("Riding · Sweet Spot");
        assert!(!background.set_live_notification(NotificationRole::Owner, Some(&running)));
        assert!(!background.set_live_notification(NotificationRole::Owner, Some(&running)));
        assert_eq!(
            notifications_calls(&notifications),
            [
                "configure(Live ride|Live values and pause while a ride runs — on this phone or in the cluster)",
                "configure(Live ride|Live values and pause while a ride runs — on this phone or in the cluster)",
            ],
            "the channel is retried while it refuses"
        );

        // An accepting bridge: the refused state is posted on the next call.
        let accepting = FakeNotifications::accepting();
        let calls = Arc::clone(&accepting.calls);
        let background = AndroidBackground::with_notification_bridge(
            FakeBridge::accepting(),
            FakeNotifications {
                calls,
                accept: true,
            },
        );
        assert!(background.set_live_notification(NotificationRole::Owner, Some(&running)));
        assert!(background.set_live_notification(NotificationRole::Owner, Some(&running)));
        assert_eq!(
            notifications_calls(&accepting),
            [
                "configure(Live ride|Live values and pause while a ride runs — on this phone or in the cluster)",
                "show(owner, Riding · Sweet Spot)",
            ]
        );
    }
}
