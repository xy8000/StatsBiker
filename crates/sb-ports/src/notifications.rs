//! The live ride notification port (PLT-22, CLU-10; issue #699).
//!
//! The shell renders the live notification in Rust (`sb-app` turns the ride
//! read model into a [`RideNotification]`) and pushes it to the platform while
//! a ride runs — this phone's own ride or a cluster ride mirrored here. The
//! port is plain data: no copy keys, no serde, no platform types, so the
//! adapter serialises the finished strings to the Android notification layer
//! and the tests drive a recording double.
//!
//! Two roles share the one port: the owner (this phone records the ride) and
//! the mirror (another member hosts the ride, the replicated session document
//! carries it). `None` clears the role's notification. `false` answers that
//! the platform refused (no activity, notifications denied, a JNI failure);
//! the caller retries on its next pass and the ride never fails because a
//! notification could not be posted.

/// Which live notification a call addresses: the owner's foreground-service
/// notification or the mirror's plain ongoing notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotificationRole {
    Owner,
    Mirror,
}

impl NotificationRole {
    /// The contract word the Android bridge reads (`owner` | `mirror`).
    pub fn word(self) -> &'static str {
        match self {
            NotificationRole::Owner => "owner",
            NotificationRole::Mirror => "mirror",
        }
    }
}

/// The one quick action a live notification offers (operator 2026-12-31:
/// Pause/Resume only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationAction {
    Pause,
    Resume,
}

impl NotificationAction {
    /// The contract word the Android bridge reads (`pause` | `resume`).
    pub fn word(self) -> &'static str {
        match self {
            NotificationAction::Pause => "pause",
            NotificationAction::Resume => "resume",
        }
    }
}

/// One rendered live notification: the finished strings the platform draws
/// and the one action slot. `action = Some` is a live button;
/// `action_label = Some(label)` with `action = None` is the inert pending
/// button (`Pause…` / `Continue…`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RideNotification {
    pub title: String,
    pub text: String,
    /// The expanded InboxStyle lines, at most four.
    pub lines: Vec<String>,
    /// The expanded InboxStyle summary line.
    pub summary: Option<String>,
    pub action: Option<NotificationAction>,
    pub action_label: Option<String>,
}

/// The platform's live notification surface (PLT-22, CLU-10; issue #699).
pub trait LiveNotificationPort {
    /// Post or update the role's live notification; `None` clears it. `false`
    /// when the platform refused (no activity, notifications denied, a JNI
    /// failure) — the caller retries on its next pass and never fails the
    /// ride.
    fn set_live_notification(
        &self,
        role: NotificationRole,
        notification: Option<&RideNotification>,
    ) -> bool;
}

/// The Kotlin → shell direction: a press on the notification's action button
/// reaches the shell as one [`NotificationAction`].
pub trait NotificationActionSink: Send + Sync {
    fn forward(&self, action: NotificationAction);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The contract words the Android bridge reads are pinned here: a change
    /// breaks the Kotlin payload parser and the receiver word mapping.
    #[test]
    fn the_contract_words_match_the_pinned_jni_contract() {
        assert_eq!(NotificationRole::Owner.word(), "owner");
        assert_eq!(NotificationRole::Mirror.word(), "mirror");
        assert_eq!(NotificationAction::Pause.word(), "pause");
        assert_eq!(NotificationAction::Resume.word(), "resume");
    }

    /// A platform with no notification surface refuses every call and clears
    /// nothing.
    struct NoLiveNotification;

    impl LiveNotificationPort for NoLiveNotification {
        fn set_live_notification(
            &self,
            _role: NotificationRole,
            _notification: Option<&RideNotification>,
        ) -> bool {
            false
        }
    }

    #[test]
    fn a_platform_without_a_notification_surface_refuses_every_call() {
        let port = NoLiveNotification;
        let notification = RideNotification {
            title: "Riding · Free ride".to_string(),
            text: "245 W · 12:04 elapsed".to_string(),
            ..Default::default()
        };
        assert!(!port.set_live_notification(NotificationRole::Owner, Some(&notification)));
        assert!(!port.set_live_notification(NotificationRole::Owner, None));
        assert!(!port.set_live_notification(NotificationRole::Mirror, None));
    }
}
