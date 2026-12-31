//! The live-notification doubles and the calls a shell test can read back
//! (PLT-22, CLU-10; issue #699).
//!
//! The shell pushes a rendered live notification per role through
//! `LiveNotificationPort`; this double records every `(role, notification)`
//! call in order and can refuse them the way a phone without an activity or
//! with notifications denied does. `FakeNotificationActionSink` records the
//! actions the bridge delivered back.

use std::sync::{Arc, Mutex, MutexGuard};

use sb_ports::{
    LiveNotificationPort, NotificationAction, NotificationActionSink, NotificationRole,
    RideNotification,
};

#[derive(Debug)]
struct State {
    calls: Vec<(NotificationRole, Option<RideNotification>)>,
    accept: bool,
}

/// An in-memory `LiveNotificationPort` double: records every call, keys the
/// latest accepted notification per role, and refuses every call when
/// `set_accept(false)` is set. Clones share the same record.
#[derive(Debug, Clone)]
pub struct FakeLiveNotification {
    state: Arc<Mutex<State>>,
}

impl Default for FakeLiveNotification {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeLiveNotification {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(State {
                calls: Vec::new(),
                accept: true,
            })),
        }
    }

    fn locked(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Whether the port answers `true` (`false` models a denied notification
    /// surface).
    pub fn set_accept(&self, accept: bool) {
        self.locked().accept = accept;
    }

    /// Every call the shell made, in order.
    pub fn calls(&self) -> Vec<(NotificationRole, Option<RideNotification>)> {
        self.locked().calls.clone()
    }

    /// The last notification pushed for `role` (the last `Some` call, or
    /// `None` when the last call for that role cleared it).
    pub fn current(&self, role: NotificationRole) -> Option<RideNotification> {
        let mut current = None;
        for (called_role, notification) in &self.locked().calls {
            if *called_role == role {
                current = notification.clone();
            }
        }
        current
    }
}

impl LiveNotificationPort for FakeLiveNotification {
    fn set_live_notification(
        &self,
        role: NotificationRole,
        notification: Option<&RideNotification>,
    ) -> bool {
        let mut state = self.locked();
        state.calls.push((role, notification.cloned()));
        state.accept
    }
}

/// A `NotificationActionSink` double recording every action the bridge
/// forwarded, in order.
#[derive(Debug, Clone, Default)]
pub struct FakeNotificationActionSink {
    actions: Arc<Mutex<Vec<NotificationAction>>>,
}

impl FakeNotificationActionSink {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every action forwarded since the last call of [`Self::take`].
    pub fn actions(&self) -> Vec<NotificationAction> {
        self.actions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// The forwarded actions, emptying the record.
    pub fn take(&self) -> Vec<NotificationAction> {
        let mut actions = self
            .actions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        std::mem::take(&mut *actions)
    }
}

impl NotificationActionSink for FakeNotificationActionSink {
    fn forward(&self, action: NotificationAction) {
        self.actions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(action);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notification_double_records_and_can_refuse() {
        let fake = FakeLiveNotification::new();
        let notification = RideNotification {
            title: "Riding · Sweet Spot".to_owned(),
            ..Default::default()
        };
        assert!(fake.set_live_notification(NotificationRole::Owner, Some(&notification)));
        assert_eq!(
            fake.current(NotificationRole::Owner).map(|n| n.title),
            Some("Riding · Sweet Spot".to_owned())
        );
        assert!(fake.current(NotificationRole::Mirror).is_none());
        assert!(fake.set_live_notification(NotificationRole::Owner, None));
        assert!(fake.current(NotificationRole::Owner).is_none());
        fake.set_accept(false);
        assert!(!fake.set_live_notification(NotificationRole::Owner, Some(&notification)));
        assert_eq!(fake.calls().len(), 3);
    }

    #[test]
    fn the_action_sink_records_and_drains() {
        let sink = FakeNotificationActionSink::new();
        sink.forward(NotificationAction::Pause);
        sink.forward(NotificationAction::Resume);
        assert_eq!(
            sink.take(),
            [NotificationAction::Pause, NotificationAction::Resume]
        );
        assert!(sink.actions().is_empty());
    }
}
