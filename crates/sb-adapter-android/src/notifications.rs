//! The Android live notification bridge (PLT-22, CLU-10; issue #699).
//!
//! The Rust side of the Kotlin contract pinned by the Architect comment on
//! issue #699: the rendered `RideNotification` becomes one JSON payload that
//! the companion object of `RideRecordingService` (`showLive(payload)` /
//! `clearLive(role)` / `configureChannel(name, description)`) draws, and the
//! non-exported `RideActionReceiver` reports a pressed action back through
//! `Java_de_xy8000_statsbiker_RideActionReceiver_nativeAction(action)`.
//!
//! The payload builder, the action word mapping and the sink forwarding are
//! unit-tested on the host; the JNI bridge ([`crate::jni_bridge::JniNotifications`])
//! is exercised on the device only (the Android card's proof).

use std::sync::{Arc, Mutex};

use sb_ports::{NotificationAction, NotificationActionSink, NotificationRole, RideNotification};

/// The receiver's action words (pinned JNI contract: `ACTION_PAUSE = 0`,
/// `ACTION_RESUME = 1`).
pub const ACTION_PAUSE: i32 = 0;
pub const ACTION_RESUME: i32 = 1;

/// The bridge into the Kotlin notification layer: private to the crate, so
/// the JNI bridge (Android target) and the fake bridge (host tests) implement
/// the same three calls.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub(crate) trait NotificationBridge {
    /// `RideRecordingService.configureChannel(name, description)` — create or
    /// rename the one channel `ride_recording` with the Rust-rendered copy.
    fn configure_channel(&self, name: &str, description: &str) -> bool;
    /// `RideRecordingService.showLive(payload)` — post or update the role's
    /// live notification from the JSON payload.
    fn show(&self, role: NotificationRole, notification: &RideNotification) -> bool;
    /// `RideRecordingService.clearLive(role)` — remove the role's live
    /// notification.
    fn clear(&self, role: NotificationRole) -> bool;
}

/// One JSON string literal: quotes, backslashes and control characters
/// escaped (no serde; the payload is the only JSON this crate writes).
pub fn json_quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            character if (character as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", character as u32));
            }
            character => out.push(character),
        }
    }
    out.push('"');
    out
}

/// The `showLive` payload: one JSON object
/// `{"role":…,"title":…,"text":…,"lines":[…],"summary":…,"action":…,"actionLabel":…}`.
pub fn payload(role: NotificationRole, notification: &RideNotification) -> String {
    let lines = notification
        .lines
        .iter()
        .map(|line| json_quote(line))
        .collect::<Vec<_>>()
        .join(",");
    let summary = match &notification.summary {
        Some(summary) => json_quote(summary),
        None => "null".to_owned(),
    };
    let action = match notification.action {
        Some(action) => json_quote(action.word()),
        None => "null".to_owned(),
    };
    let action_label = match &notification.action_label {
        Some(label) => json_quote(label),
        None => "null".to_owned(),
    };
    format!(
        "{{\"role\":{},\"title\":{},\"text\":{},\"lines\":[{}],\"summary\":{},\"action\":{},\"actionLabel\":{}}}",
        json_quote(role.word()),
        json_quote(&notification.title),
        json_quote(&notification.text),
        lines,
        summary,
        action,
        action_label
    )
}

/// The sink the shell registered (one shell per process): the JNI callback
/// looks it up here and forwards the mapped action.
static ACTION_SINK: Mutex<Option<Arc<dyn NotificationActionSink>>> = Mutex::new(None);

/// Map the receiver's action word onto [`NotificationAction`]; an unknown
/// word is `None` — a newer Kotlin side is ignored, never guessed.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub fn action_from_word(word: i32) -> Option<NotificationAction> {
    match word {
        ACTION_PAUSE => Some(NotificationAction::Pause),
        ACTION_RESUME => Some(NotificationAction::Resume),
        _ => None,
    }
}

/// Map one `nativeAction(action)` call and forward it to the registered sink;
/// answers whether the word was known. No sink (no shell yet) or an unknown
/// word is a no-op — the Kotlin thread never crashes on a press.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub fn deliver_word(word: i32) -> bool {
    let Some(action) = action_from_word(word) else {
        return false;
    };
    let sink = ACTION_SINK.lock().ok().and_then(
        |slot: std::sync::MutexGuard<'_, Option<Arc<dyn NotificationActionSink>>>| slot.clone(),
    );
    if let Some(sink) = sink {
        sink.forward(action);
    }
    true
}

/// The shell registers its sink here (called once from `Shell::build` on
/// Android, issue #699): the receiver forwards each pressed action to it. A
/// second call replaces the sink.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub fn install_sink(sink: Arc<dyn NotificationActionSink>) {
    *ACTION_SINK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(sink);
}

/// Keeps the exported JNI entry point
/// (`Java_de_xy8000_statsbiker_RideActionReceiver_nativeAction`) linked into
/// the app's cdylib: the JVM resolves the symbol by name and no Rust code
/// calls it.
#[cfg(target_os = "android")]
pub fn bind_jni() {
    let entry: extern "system" fn(
        jni::EnvUnowned<'_>,
        jni::objects::JObject<'_>,
        jni::sys::jint,
    ) -> jni::sys::jboolean =
        crate::jni_bridge::Java_de_xy8000_statsbiker_RideActionReceiver_nativeAction;
    std::hint::black_box(entry as *const ());
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::RideNotification;

    #[test]
    fn the_json_quote_escapes_quotes_backslashes_and_controls() {
        assert_eq!(json_quote("plain"), "\"plain\"");
        assert_eq!(json_quote("a\"b"), "\"a\\\"b\"");
        assert_eq!(json_quote("a\\b"), "\"a\\\\b\"");
        assert_eq!(json_quote("a\nb\tc\r"), "\"a\\nb\\tc\\r\"");
        assert_eq!(json_quote("\u{1}"), "\"\\u0001\"");
    }

    #[test]
    fn the_payload_carries_the_pinned_keys_and_values() {
        let notification = RideNotification {
            title: "Riding · Sweet Spot".to_owned(),
            text: "245 W of 258 W · 2:31 left".to_owned(),
            lines: vec![
                "Power 245 W · Target 258 W".to_owned(),
                "line \"two\"".to_owned(),
            ],
            summary: Some("Recording on this phone".to_owned()),
            action: Some(NotificationAction::Pause),
            action_label: Some("Pause".to_owned()),
        };
        let json = payload(NotificationRole::Owner, &notification);
        assert_eq!(
            json,
            "{\"role\":\"owner\",\"title\":\"Riding · Sweet Spot\",\"text\":\"245 W of 258 W · 2:31 left\",\"lines\":[\"Power 245 W · Target 258 W\",\"line \\\"two\\\"\"],\"summary\":\"Recording on this phone\",\"action\":\"pause\",\"actionLabel\":\"Pause\"}"
        );
        let mirror = RideNotification {
            summary: None,
            action: None,
            action_label: Some("Pause…".to_owned()),
            ..notification
        };
        let json = payload(NotificationRole::Mirror, &mirror);
        assert!(json.starts_with("{\"role\":\"mirror\","));
        assert!(json.contains("\"summary\":null"));
        assert!(json.contains("\"action\":null"));
        assert!(json.contains("\"actionLabel\":\"Pause…\""));
    }

    #[derive(Clone, Default)]
    struct FakeSink(Arc<Mutex<Vec<NotificationAction>>>);

    impl FakeSink {
        fn actions(&self) -> Vec<NotificationAction> {
            self.0
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone()
        }
    }

    impl NotificationActionSink for FakeSink {
        fn forward(&self, action: NotificationAction) {
            self.0
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(action);
        }
    }

    #[test]
    fn the_action_words_map_and_unknown_words_are_ignored() {
        assert_eq!(action_from_word(0), Some(NotificationAction::Pause));
        assert_eq!(action_from_word(1), Some(NotificationAction::Resume));
        assert_eq!(action_from_word(2), None);
        assert_eq!(action_from_word(-1), None);
    }

    #[test]
    fn deliver_word_forwards_mapped_actions_to_the_installed_sink() {
        let sink = FakeSink::default();
        install_sink(Arc::new(sink.clone()));
        assert!(deliver_word(ACTION_PAUSE));
        assert!(deliver_word(ACTION_RESUME));
        assert!(!deliver_word(7), "an unknown word is refused, not guessed");
        assert_eq!(
            sink.actions(),
            [NotificationAction::Pause, NotificationAction::Resume]
        );
    }
}
