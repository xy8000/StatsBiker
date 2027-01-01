//! The live ride notification: snapshot, copy and the mirror's pending rule
//! (PLT-22, CLU-10; issue #699).
//!
//! Pure module: no port, no clock (every call takes `now_ms`), unit-testable —
//! the [`crate::notices`] precedent. The shell builds a neutral
//! [`LiveRideView`] from its own read model ([`owner_view`] from the
//! [`SessionSnapshot`] of the recording ride, [`mirror_view`] from the
//! replicated session document's [`ClusterRideView`]), renders it into an
//! `sb_ports::RideNotification` ([`render`]) and pushes it through
//! `sb_ports::LiveNotificationPort`. The Android notification layer holds no
//! copy: every finished string is rendered here.
//!
//! The copy lives once in this module. The `pub const` names below are the
//! catalogue keys of the design table (`notifications.*`); the reused words
//! (`Pause`, `Continue`, `N.A.`, `Free ride`, `stale`) are pinned to the UI
//! string table by the layout tests.

use sb_domain::NoticeSeverity;
use sb_ports::{
    ClusterPlatform, NotificationAction, RideNotification, SessionMemberRole, SessionNoticeKind,
};

use crate::cluster_session::{ClusterRideView, ClusterSessionView};
use crate::flow::{SessionSnapshot, SessionState};
use crate::live::{MetricReading, STALE_AFTER_MS};

// --- the copy (design table, key names `notifications.*`) -----------------

/// `notifications.channel.name`
pub const CHANNEL_NAME: &str = "Live ride";
/// `notifications.channel.description`
pub const CHANNEL_DESCRIPTION: &str =
    "Live values and pause while a ride runs — on this phone or in the cluster";
/// `notifications.state.riding`
pub const STATE_RIDING: &str = "Riding";
/// `notifications.state.paused`
pub const STATE_PAUSED: &str = "Paused";
/// `notifications.state.mirrored`
pub const STATE_MIRRORED: &str = "Mirrored";
/// `notifications.summary.recordingHere`
pub const SUMMARY_RECORDING_HERE: &str = "Recording on this phone";
/// `notifications.summary.notApplied`
pub const SUMMARY_NOT_APPLIED: &str = "Not applied";
/// `notifications.unit.power`
pub const UNIT_POWER: &str = "W";
/// `notifications.unit.cadence`
pub const UNIT_CADENCE: &str = "rpm";
/// `notifications.unit.heartRate`
pub const UNIT_HEART_RATE: &str = "bpm";
/// `notifications.value.stale`
pub const VALUE_STALE: &str = "stale";
/// `notifications.notice.noEligibleMain`
pub const NOTICE_NO_ELIGIBLE_MAIN: &str = "No eligible Main";
/// `notifications.notice.noQuorum`
pub const NOTICE_NO_QUORUM: &str = "No quorum";
/// `common.pause` (reused, not duplicated in the catalogue)
pub const PAUSE: &str = "Pause";
/// `common.continue` (reused)
pub const CONTINUE: &str = "Continue";
/// `common.notAvailable` (reused)
pub const NOT_AVAILABLE: &str = "N.A.";
/// `screens.workout.freeRide` (reused)
pub const FREE_RIDE: &str = "Free ride";

/// The highest SIM gear of a free ride (`Resistance n / 9`, WKT-26).
pub const RESISTANCE_MAX: u8 = 9;

/// How long a mirror waits for the Main's phase change before it reverts the
/// notification and shows the quiet `Not applied` summary (CLU-10, issue #695).
pub const NOT_APPLIED_TIMEOUT_MS: i64 = 5_000;
/// How long the `Not applied` summary stays before the role summary returns.
pub const NOT_APPLIED_WINDOW_MS: i64 = 5_000;

// --- the neutral view ------------------------------------------------------

/// Which role the notification plays and, for a mirror, the controlling
/// device label (`<name> · <platform>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveRole {
    Owner,
    Mirror { controlled_by: String },
}

/// The one quick action a live notification offers (operator 2026-12-31:
/// Pause/Resume only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveAction {
    Pause,
    Resume,
}

impl LiveAction {
    /// The action button's label: `Pause` (running) / `Continue` (paused).
    pub fn label(self) -> &'static str {
        match self {
            LiveAction::Pause => PAUSE,
            LiveAction::Resume => CONTINUE,
        }
    }

    /// The inert pending label (`Pause…` / `Continue…`).
    pub fn pending_label(self) -> String {
        format!("{}…", self.label())
    }

    /// The contract word the notification port carries.
    pub fn notification_action(self) -> NotificationAction {
        match self {
            LiveAction::Pause => NotificationAction::Pause,
            LiveAction::Resume => NotificationAction::Resume,
        }
    }

    /// Map the port's action back onto the view's action.
    pub fn from_notification(action: NotificationAction) -> Self {
        match action {
            NotificationAction::Pause => LiveAction::Pause,
            NotificationAction::Resume => LiveAction::Resume,
        }
    }
}

/// One metric as the notification draws it: a value, no measurement at all
/// (`N.A.`) or a sample past the stale threshold (`stale`, never the number).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metric<T> {
    Missing,
    Stale,
    Value(T),
}

/// Neutral input built by the caller from its own read model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveRideView {
    pub role: LiveRole,
    pub paused: bool,
    pub free_ride: bool,
    /// The planned block label of the executing interval; `None` on a free
    /// ride or when the read carries none.
    pub block: Option<String>,
    /// The workout name, the title fallback when no block label is present.
    pub workout_name: Option<String>,
    pub power: Metric<u16>,
    pub cadence: Metric<u8>,
    pub heart_rate: Metric<u8>,
    pub target_w: Option<u16>,
    pub interval_remaining_ms: i64,
    pub workout_remaining_ms: i64,
    pub elapsed_ms: i64,
    /// The free ride's SIM gear `0..=9` while SIM is in force.
    pub gear_level: Option<u8>,
    /// The S7 override title (already resolved to a string).
    pub notice: Option<String>,
    /// What the action slot does right now; `None` = no actable session.
    pub action: Option<LiveAction>,
}

fn power_metric(reading: &MetricReading<sb_domain::Watt>) -> Metric<u16> {
    match reading.value {
        Some(_) if reading.stale => Metric::Stale,
        Some(watts) => Metric::Value(watts.value()),
        None => Metric::Missing,
    }
}

fn u8_metric(reading: &MetricReading<u8>) -> Metric<u8> {
    match reading.value {
        Some(_) if reading.stale => Metric::Stale,
        Some(value) => Metric::Value(value),
        None => Metric::Missing,
    }
}

/// Owner (from `&SessionSnapshot`): `None` unless a ride is running. The
/// current block label comes from the live overview at `block_index`;
/// metrics from the live read model (value / stale flag); the S7 notice is
/// the first open warning notice; the action is Pause while running and
/// Continue while paused.
pub fn owner_view(snapshot: &SessionSnapshot) -> Option<LiveRideView> {
    if snapshot.state != SessionState::Running {
        return None;
    }
    let live = snapshot.live.as_ref()?;
    let block = if live.free_ride {
        None
    } else {
        snapshot
            .block_index
            .and_then(|index| live.overview.get(index))
            .map(|overview| overview.label.trim().to_owned())
            .filter(|label| !label.is_empty())
    };
    let notice = live
        .notices
        .iter()
        .find(|view| {
            view.notice.is_open()
                && matches!(
                    view.notice.severity,
                    NoticeSeverity::Warning | NoticeSeverity::Danger
                )
        })
        .map(|view| view.title.clone());
    let action = if snapshot.paused {
        LiveAction::Resume
    } else {
        LiveAction::Pause
    };
    Some(LiveRideView {
        role: LiveRole::Owner,
        paused: snapshot.paused,
        free_ride: live.free_ride,
        block,
        workout_name: snapshot.name.clone(),
        power: power_metric(&live.power),
        cadence: u8_metric(&live.cadence),
        heart_rate: u8_metric(&live.heart_rate),
        target_w: snapshot.target_w.map(|watts| watts.value()),
        interval_remaining_ms: live.block_remaining_ms,
        workout_remaining_ms: live.workout_remaining_ms,
        elapsed_ms: snapshot.elapsed_ms,
        gear_level: live.gear_level,
        notice,
        action: Some(action),
    })
}

fn platform_word(platform: ClusterPlatform) -> &'static str {
    match platform {
        ClusterPlatform::Laptop => "laptop",
        ClusterPlatform::Phone => "phone",
    }
}

fn mirror_metric<T: Copy>(value: Option<T>, age_ms: Option<u64>) -> Metric<T> {
    match value {
        Some(value) => {
            if age_ms.is_some_and(|age| age >= STALE_AFTER_MS as u64) {
                Metric::Stale
            } else {
                Metric::Value(value)
            }
        }
        None => Metric::Missing,
    }
}

/// Mirror (from #695's `ClusterRideView` + `ClusterSessionView`): `None` when
/// the ride is absent or finished. The values are the Main's displayed
/// values, unchanged; stale is `age >= STALE_AFTER_MS` (the same 2 s
/// constant as the live read model). The action is offered only when the
/// session is actable (quorum held, role `main`/`mirrored`, the own member
/// row not display-only).
pub fn mirror_view(ride: &ClusterRideView, session: &ClusterSessionView) -> Option<LiveRideView> {
    if !sb_domain::cluster_session::ride_phase_is_live(&ride.phase) {
        return None;
    }
    let paused = ride.phase == "paused";
    let host_fallback = ride
        .host_device_name
        .clone()
        .unwrap_or_else(|| ride.host_device_id.clone());
    let controlled_by = match session
        .members
        .iter()
        .find(|member| member.device_id == ride.host_device_id)
    {
        Some(member) => {
            let name = if member.name.trim().is_empty() {
                host_fallback
            } else {
                member.name.clone()
            };
            format!("{name} · {}", platform_word(member.platform))
        }
        None => host_fallback,
    };
    let notice = session
        .notice
        .as_ref()
        .and_then(|notice| match notice.kind {
            SessionNoticeKind::NoEligibleMain => Some(NOTICE_NO_ELIGIBLE_MAIN.to_owned()),
            SessionNoticeKind::QuorumLoss => Some(NOTICE_NO_QUORUM.to_owned()),
            _ => None,
        });
    let own_row = session
        .members
        .iter()
        .find(|member| member.role == session.role);
    let actable = session.quorum.held
        && matches!(
            session.role,
            SessionMemberRole::Main | SessionMemberRole::Mirrored
        )
        && !own_row.is_some_and(|member| member.display_only);
    let action = if actable {
        Some(if paused {
            LiveAction::Resume
        } else {
            LiveAction::Pause
        })
    } else {
        None
    };
    Some(LiveRideView {
        role: LiveRole::Mirror { controlled_by },
        paused,
        free_ride: ride.free_ride,
        block: ride.block_label.clone(),
        workout_name: None,
        power: mirror_metric(ride.metrics.power_w, ride.metrics.power_age_ms),
        cadence: mirror_metric(ride.metrics.cadence_rpm, ride.metrics.cadence_age_ms),
        heart_rate: mirror_metric(ride.metrics.heart_rate_bpm, ride.metrics.heart_rate_age_ms),
        target_w: ride.target_w,
        // The replicated document publishes the Main's two clocks separately
        // (issue 699): the executing block's clock and the workout's clock.
        interval_remaining_ms: ride.block_remaining_ms,
        workout_remaining_ms: ride.remaining_ms,
        elapsed_ms: ride.elapsed_ms,
        gear_level: ride.gear_level,
        notice,
        action,
    })
}

// --- rendering -------------------------------------------------------------

/// The app's clock format: `m:ss` under an hour, `h:mm:ss` from 3600 s.
pub fn format_duration(ms: i64) -> String {
    let total = (ms.max(0) as u64) / 1_000;
    let hours = total / 3_600;
    let minutes = (total % 3_600) / 60;
    let seconds = total % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// `{value} {unit}`, `N.A.` for a missing sample, `stale` for a stale one.
fn metric_text<T: std::fmt::Display>(metric: &Metric<T>, unit: &str) -> String {
    match metric {
        Metric::Value(value) => format!("{value} {unit}"),
        Metric::Stale => VALUE_STALE.to_owned(),
        Metric::Missing => NOT_AVAILABLE.to_owned(),
    }
}

/// Render a view into the platform's notification: title, collapsed text,
/// up to four expanded lines, summary and the one action slot. An
/// `action_label_override` renders the inert pending button (the action is
/// dropped, the label shows `{action}…`).
pub fn render(view: &LiveRideView, action_label_override: Option<&str>) -> RideNotification {
    let state = match (&view.role, view.paused) {
        (_, true) => STATE_PAUSED,
        (LiveRole::Owner, false) => STATE_RIDING,
        (LiveRole::Mirror { .. }, false) => STATE_MIRRORED,
    };
    let block = if view.free_ride {
        Some(FREE_RIDE.to_owned())
    } else {
        view.block
            .clone()
            .filter(|label| !label.trim().is_empty())
            .or_else(|| {
                view.workout_name
                    .clone()
                    .filter(|name| !name.trim().is_empty())
            })
    };
    let title = match block {
        Some(block) => format!("{state} · {block}"),
        None => state.to_owned(),
    };

    let interval = format_duration(view.interval_remaining_ms);
    let workout = format_duration(view.workout_remaining_ms);
    let elapsed = format_duration(view.elapsed_ms);
    let power = metric_text(&view.power, UNIT_POWER);
    let cadence = metric_text(&view.cadence, UNIT_CADENCE);
    let heart_rate = metric_text(&view.heart_rate, UNIT_HEART_RATE);

    let text = if let Some(notice) = &view.notice {
        notice.clone()
    } else if view.free_ride {
        if view.paused {
            format!("Elapsed {elapsed}")
        } else {
            match &view.power {
                Metric::Value(value) => format!("{value} W · {elapsed} elapsed"),
                Metric::Stale => format!("Power stale · {elapsed} elapsed"),
                Metric::Missing => format!("Power {NOT_AVAILABLE} · {elapsed} elapsed"),
            }
        }
    } else if view.paused {
        format!("Interval left {interval} · Workout left {workout}")
    } else {
        match &view.power {
            Metric::Value(value) => match view.target_w {
                Some(target) => format!("{value} W of {target} W · {interval} left"),
                None => format!("{value} W · {interval} left"),
            },
            Metric::Stale => format!("Power stale · {interval} left"),
            Metric::Missing => format!("Power {NOT_AVAILABLE} · {interval} left"),
        }
    };

    let mut lines: Vec<String> = Vec::new();
    if view.free_ride {
        match view.target_w {
            Some(target) => lines.push(format!("Power {power} · Target {target} W")),
            None => lines.push(format!("Power {power}")),
        }
        lines.push(format!("Cadence {cadence} · Heart rate {heart_rate}"));
        lines.push(format!("Elapsed {elapsed}"));
        if let Some(gear) = view.gear_level {
            lines.push(format!("Resistance {gear} / {RESISTANCE_MAX}"));
        }
    } else {
        match view.target_w {
            Some(target) => lines.push(format!("Power {power} · Target {target} W")),
            None => lines.push(format!("Power {power}")),
        }
        lines.push(format!("Cadence {cadence} · Heart rate {heart_rate}"));
        lines.push(format!("Interval left {interval} · Workout left {workout}"));
    }
    if let Some(notice) = &view.notice {
        lines.insert(0, notice.clone());
    }
    lines.truncate(4);

    let summary = match &view.role {
        LiveRole::Owner => SUMMARY_RECORDING_HERE.to_owned(),
        LiveRole::Mirror { controlled_by } => format!("Controlled by {controlled_by}"),
    };

    let (action, action_label) = match action_label_override {
        Some(label) => (None, Some(label.to_owned())),
        None => match view.action {
            Some(action) => (
                Some(action.notification_action()),
                Some(action.label().to_owned()),
            ),
            None => (None, None),
        },
    };

    RideNotification {
        title,
        text,
        lines,
        summary: Some(summary),
        action,
        action_label,
    }
}

// --- the mirror's pending / not-applied rule -------------------------------

#[derive(Debug, Clone)]
struct PendingPress {
    action: LiveAction,
    pressed_at_ms: i64,
}

/// The mirror's pending rule (CLU-10, Design S6): a press renders the inert
/// `Pause…` / `Continue…` label; the Main's phase change clears it and renders
/// the new base; 5 s without the change reverts the base and shows the quiet
/// `Not applied` summary for 5 s. The owner never uses this — its press
/// applies locally at once.
#[derive(Debug, Default)]
pub struct MirrorNotificationTracker {
    pending: Option<PendingPress>,
    not_applied_until_ms: Option<i64>,
}

impl MirrorNotificationTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether a press is still pending (tests and diagnostics).
    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Record a press on a mirror: enters pending at `now_ms`; a second press
    /// while one is pending is ignored and answers `false`.
    pub fn press(&mut self, action: LiveAction, now_ms: i64) -> bool {
        if self.pending.is_some() {
            return false;
        }
        self.pending = Some(PendingPress {
            action,
            pressed_at_ms: now_ms,
        });
        self.not_applied_until_ms = None;
        true
    }

    /// One 1 Hz observation: renders pending, applied, the 5 s `Not applied`
    /// window or the base state. `None` = clear the mirror notification.
    pub fn observe(
        &mut self,
        view: Option<&LiveRideView>,
        now_ms: i64,
    ) -> Option<RideNotification> {
        let Some(view) = view else {
            self.pending = None;
            self.not_applied_until_ms = None;
            return None;
        };
        let base = render(view, None);
        if let Some(pending) = self.pending.clone() {
            let expected_paused = matches!(pending.action, LiveAction::Pause);
            if view.paused == expected_paused {
                self.pending = None;
                self.not_applied_until_ms = None;
                return Some(base);
            }
            if now_ms.saturating_sub(pending.pressed_at_ms) >= NOT_APPLIED_TIMEOUT_MS {
                self.pending = None;
                self.not_applied_until_ms = Some(now_ms.saturating_add(NOT_APPLIED_WINDOW_MS));
                let mut notification = base;
                notification.summary = Some(SUMMARY_NOT_APPLIED.to_owned());
                return Some(notification);
            }
            let label = pending.action.pending_label();
            return Some(render(view, Some(&label)));
        }
        if let Some(until) = self.not_applied_until_ms {
            if now_ms < until {
                let mut notification = base;
                notification.summary = Some(SUMMARY_NOT_APPLIED.to_owned());
                return Some(notification);
            }
            self.not_applied_until_ms = None;
        }
        Some(base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metric_reading<T>(value: Option<T>, stale: bool) -> MetricReading<T> {
        MetricReading {
            value,
            source: None,
            age_ms: Some(0),
            stale,
        }
    }

    fn planned_view() -> LiveRideView {
        LiveRideView {
            role: LiveRole::Owner,
            paused: false,
            free_ride: false,
            block: Some("Sweet Spot".to_owned()),
            workout_name: Some("Threshold 3x12".to_owned()),
            power: Metric::Value(245),
            cadence: Metric::Value(88),
            heart_rate: Metric::Value(142),
            target_w: Some(258),
            interval_remaining_ms: 151_000,
            workout_remaining_ms: 872_000,
            elapsed_ms: 754_000,
            gear_level: None,
            notice: None,
            action: Some(LiveAction::Pause),
        }
    }

    fn mirror_planned_view() -> LiveRideView {
        LiveRideView {
            role: LiveRole::Mirror {
                controlled_by: "Pixel 8 · phone".to_owned(),
            },
            ..planned_view()
        }
    }

    /// Design §2: the S1 planned planned ride renders the Design's own row.
    #[test]
    fn the_s1_planned_owner_renders_the_design_table_row() {
        let notification = render(&planned_view(), None);
        assert_eq!(notification.title, "Riding · Sweet Spot");
        assert_eq!(notification.text, "245 W of 258 W · 2:31 left");
        assert_eq!(
            notification.lines,
            [
                "Power 245 W · Target 258 W",
                "Cadence 88 rpm · Heart rate 142 bpm",
                "Interval left 2:31 · Workout left 14:32",
            ]
        );
        assert_eq!(
            notification.summary.as_deref(),
            Some("Recording on this phone")
        );
        assert_eq!(notification.action, Some(NotificationAction::Pause));
        assert_eq!(notification.action_label.as_deref(), Some("Pause"));
    }

    /// Design §2: S2 planned paused drops the watts from the collapsed text
    /// and offers Continue; the expanded lines keep the frozen values.
    #[test]
    fn the_s2_paused_planned_renders_times_only_and_continue() {
        let mut view = planned_view();
        view.paused = true;
        view.action = Some(LiveAction::Resume);
        let notification = render(&view, None);
        assert_eq!(notification.title, "Paused · Sweet Spot");
        assert_eq!(notification.text, "Interval left 2:31 · Workout left 14:32");
        assert_eq!(
            notification.lines[0], "Power 245 W · Target 258 W",
            "the expanded lines stay and are read under the Paused title"
        );
        assert_eq!(notification.action, Some(NotificationAction::Resume));
        assert_eq!(notification.action_label.as_deref(), Some("Continue"));
    }

    /// Design §2: the free ride rows (S1/S2) with elapsed instead of times.
    #[test]
    fn the_free_ride_rows_render_elapsed_and_resistance() {
        let mut view = planned_view();
        view.free_ride = true;
        view.block = None;
        view.target_w = None;
        view.gear_level = Some(4);
        view.elapsed_ms = 724_000;
        let running = render(&view, None);
        assert_eq!(running.title, "Riding · Free ride");
        assert_eq!(running.text, "245 W · 12:04 elapsed");
        assert_eq!(
            running.lines,
            [
                "Power 245 W",
                "Cadence 88 rpm · Heart rate 142 bpm",
                "Elapsed 12:04",
                "Resistance 4 / 9",
            ]
        );

        view.paused = true;
        view.action = Some(LiveAction::Resume);
        let paused = render(&view, None);
        assert_eq!(paused.title, "Paused · Free ride");
        assert_eq!(paused.text, "Elapsed 12:04");
    }

    /// Design §2: an ERG free ride with a manual target shows the target on
    /// line 1 and has no resistance line.
    #[test]
    fn an_erg_free_ride_with_a_manual_target_keeps_the_target_line() {
        let mut view = planned_view();
        view.free_ride = true;
        view.block = None;
        view.target_w = Some(250);
        view.gear_level = None;
        let notification = render(&view, None);
        assert_eq!(notification.lines[0], "Power 245 W · Target 250 W");
        assert_eq!(notification.lines.len(), 3);
    }

    /// Design §2: a missing sample is `N.A.` (never 0), a stale sample is the
    /// word `stale` in place of the number, and the collapsed stale text is
    /// the powerStale template.
    #[test]
    fn missing_and_stale_metrics_render_na_and_the_stale_word() {
        let mut view = planned_view();
        view.cadence = Metric::Missing;
        view.heart_rate = Metric::Stale;
        let notification = render(&view, None);
        assert_eq!(notification.lines[1], "Cadence N.A. · Heart rate stale");
        assert_eq!(notification.lines[0], "Power 245 W · Target 258 W");

        view.power = Metric::Stale;
        view.target_w = Some(258);
        let stale = render(&view, None);
        assert_eq!(stale.text, "Power stale · 2:31 left");
        assert_eq!(stale.lines[0], "Power stale · Target 258 W");
    }

    /// Design §2: `m:ss` under an hour, `h:mm:ss` from 3600 s.
    #[test]
    fn durations_use_the_app_clock_format() {
        assert_eq!(format_duration(151_000), "2:31");
        assert_eq!(format_duration(59_999), "0:59");
        assert_eq!(format_duration(3_599_000), "59:59");
        assert_eq!(format_duration(3_600_000), "1:00:00");
        assert_eq!(format_duration(3_661_000), "1:01:01");
        assert_eq!(format_duration(-5), "0:00");
    }

    /// Design §2/S7: the notice title replaces the collapsed text and becomes
    /// expanded line 1; over four lines the last line is dropped.
    #[test]
    fn the_s7_notice_overrides_the_text_and_the_first_line() {
        let mut view = planned_view();
        view.notice = Some("Trainer connection lost".to_owned());
        let notification = render(&view, None);
        assert_eq!(notification.text, "Trainer connection lost");
        assert_eq!(notification.lines[0], "Trainer connection lost");
        assert_eq!(notification.lines.len(), 4);
        assert_eq!(
            notification.lines[3],
            "Interval left 2:31 · Workout left 14:32"
        );

        // A free ride has four base lines; the notice pushes the resistance
        // line out.
        let mut free = planned_view();
        free.free_ride = true;
        free.block = None;
        free.target_w = None;
        free.gear_level = Some(4);
        free.notice = Some("Radio suspended".to_owned());
        let notification = render(&free, None);
        assert_eq!(notification.lines.len(), 4);
        assert_eq!(notification.lines[0], "Radio suspended");
        assert_eq!(notification.lines[3], "Elapsed 12:34");
    }

    /// Design §2: the title falls back to the workout name when the block
    /// label is empty, else drops the block part.
    #[test]
    fn the_title_falls_back_to_the_workout_name_then_the_state_word() {
        let mut view = planned_view();
        view.block = Some(String::new());
        assert_eq!(render(&view, None).title, "Riding · Threshold 3x12");
        view.workout_name = None;
        assert_eq!(render(&view, None).title, "Riding");
    }

    /// Design §2: the mirror rows (S3/S4) carry the state word `Mirrored` and
    /// the `Controlled by <device>` summary.
    #[test]
    fn the_mirror_rows_render_mirrored_and_the_controlling_device() {
        let notification = render(&mirror_planned_view(), None);
        assert_eq!(notification.title, "Mirrored · Sweet Spot");
        assert_eq!(notification.text, "245 W of 258 W · 2:31 left");
        assert_eq!(
            notification.summary.as_deref(),
            Some("Controlled by Pixel 8 · phone")
        );
        let mut paused = mirror_planned_view();
        paused.paused = true;
        paused.action = Some(LiveAction::Resume);
        assert_eq!(render(&paused, None).title, "Paused · Sweet Spot");
    }

    /// Design §3: the label override renders the inert pending button and
    /// clears the action.
    #[test]
    fn the_pending_override_renders_an_inert_labelled_button() {
        let notification = render(&planned_view(), Some("Pause…"));
        assert_eq!(notification.action, None);
        assert_eq!(notification.action_label.as_deref(), Some("Pause…"));
    }

    /// PLT-22: the copy module carries the Design's exact channel strings and
    /// the reused words.
    #[test]
    fn the_notification_copy_matches_the_design_table() {
        assert_eq!(CHANNEL_NAME, "Live ride");
        assert_eq!(
            CHANNEL_DESCRIPTION,
            "Live values and pause while a ride runs — on this phone or in the cluster"
        );
        assert_eq!(STATE_RIDING, "Riding");
        assert_eq!(STATE_PAUSED, "Paused");
        assert_eq!(STATE_MIRRORED, "Mirrored");
        assert_eq!(SUMMARY_RECORDING_HERE, "Recording on this phone");
        assert_eq!(SUMMARY_NOT_APPLIED, "Not applied");
        assert_eq!(UNIT_POWER, "W");
        assert_eq!(UNIT_CADENCE, "rpm");
        assert_eq!(UNIT_HEART_RATE, "bpm");
        assert_eq!(VALUE_STALE, "stale");
        assert_eq!(NOTICE_NO_ELIGIBLE_MAIN, "No eligible Main");
        assert_eq!(NOTICE_NO_QUORUM, "No quorum");
        assert_eq!(PAUSE, "Pause");
        assert_eq!(CONTINUE, "Continue");
        assert_eq!(NOT_AVAILABLE, "N.A.");
        assert_eq!(FREE_RIDE, "Free ride");
    }

    /// PLT-22: the owner view carries the live values of a running ride and
    /// is absent while idle.
    #[test]
    fn owner_view_carries_live_values_while_running_and_none_when_idle() {
        let mut snapshot = minimal_snapshot();
        assert!(owner_view(&snapshot).is_none(), "idle has no view");
        snapshot.state = SessionState::Running;
        snapshot.live = None;
        assert!(owner_view(&snapshot).is_none(), "no read model, no view");
        snapshot.live = Some(live_readout());
        snapshot.paused = true;
        snapshot.target_w = Some(sb_domain::Watt::new(258).unwrap());
        snapshot.block_index = Some(0);
        snapshot.elapsed_ms = 754_000;
        let view = owner_view(&snapshot).expect("a running ride has a view");
        assert!(view.paused);
        assert_eq!(view.action, Some(LiveAction::Resume));
        assert_eq!(view.power, Metric::Value(245));
        assert_eq!(view.target_w, Some(258));
        assert_eq!(view.block.as_deref(), Some("Sweet Spot"));
        assert_eq!(view.interval_remaining_ms, 151_000);
        assert_eq!(view.workout_remaining_ms, 872_000);
        assert_eq!(view.elapsed_ms, 754_000);
    }

    /// PLT-22/NTC-01: the owner view picks the first open warning notice and
    /// ignores a resolved one.
    #[test]
    fn owner_view_picks_the_first_open_warning_notice() {
        let mut snapshot = minimal_snapshot();
        snapshot.state = SessionState::Running;
        let mut live = live_readout();
        live.notices = vec![
            notice_view("Link lost", sb_domain::NoticeState::Resolved),
            notice_view("Trainer connection lost", sb_domain::NoticeState::Raised),
            notice_view("Radio suspended", sb_domain::NoticeState::Raised),
        ];
        snapshot.live = Some(live);
        let view = owner_view(&snapshot).expect("a view");
        assert_eq!(view.notice.as_deref(), Some("Trainer connection lost"));
    }

    fn notice_view(title: &str, state: sb_domain::NoticeState) -> crate::notices::NoticeView {
        crate::notices::NoticeView {
            notice: sb_domain::Notice {
                id: format!("notice-{title}"),
                severity: NoticeSeverity::Warning,
                cause: sb_domain::NoticeCause::StackSuspended,
                phase: sb_domain::NoticePhase::Work,
                tone: false,
                actionability: sb_domain::NoticeActionability::Recoverable,
                primary_action: None,
                secondary_action: None,
                target_w: sb_domain::Watt::ZERO,
                measured_w: None,
                attempts: 0,
                block_index: 0,
                raised_at: sb_domain::Millis::from_millis(0),
                escalated_at: None,
                acknowledged_at: None,
                acknowledged_by: None,
                state,
                expires_at: sb_domain::Millis::from_millis(0),
                announcement: sb_domain::NoticeAnnouncement::StandingOnly,
                occurrences: 1,
            },
            title: title.to_owned(),
            body: String::new(),
        }
    }

    fn minimal_snapshot() -> SessionSnapshot {
        use sb_domain::Watt;
        SessionSnapshot {
            state: SessionState::Idle,
            workout_id: None,
            name: Some("Threshold 3x12".to_owned()),
            description: None,
            plan: None,
            repeat: None,
            total_work_kj: None,
            ride_id: None,
            elapsed_ms: 0,
            paused: false,
            in_lead_in: false,
            target_w: None,
            written_target_w: None,
            block_index: None,
            block_count: 0,
            setpoint: sb_domain::SetpointState::Idle,
            enforcing: false,
            control_mode: sb_domain::ControlMode::Erg,
            samples: 0,
            ftp: Watt::new(200).unwrap(),
            start_scale_percent: 100,
            scale_percent: 100,
            effective_ftp: Watt::new(200).unwrap(),
            max_hr_bpm: None,
            max_hr_source: None,
            hr_zones: Vec::new(),
            can_scale_up: true,
            can_scale_down: true,
            live: None,
            devices: Vec::new(),
        }
    }

    fn live_readout() -> crate::live::LiveReadout {
        use sb_domain::Watt;
        crate::live::LiveReadout {
            power: metric_reading(Some(Watt::new(245).unwrap()), false),
            cadence: metric_reading(Some(88), false),
            heart_rate: metric_reading(Some(142), false),
            interval_avg: crate::live::IntervalAvg {
                power_w: None,
                heart_rate_bpm: None,
                cadence_rpm: None,
            },
            block_remaining_ms: 151_000,
            workout_remaining_ms: 872_000,
            plan_elapsed_ms: Some(754_000),
            target_zone: None,
            tolerance_w: None,
            overview: vec![crate::live::OverviewBlock {
                label: "Sweet Spot".to_owned(),
                kind: "work",
                duration_s: 300,
                zone: sb_domain::Zone::Z3,
                height_permille: 900,
                from_permille: 900,
                to_permille: 900,
                target_w: Watt::new(258).unwrap(),
                from_w: Watt::new(258).unwrap(),
                to_w: Watt::new(258).unwrap(),
            }],
            graph: Vec::new(),
            progress_permille: 100,
            free_ride: false,
            gear_level: None,
            lead_in_remaining_ms: 0,
            erg_regulates_on: None,
            notices: Vec::new(),
            signals: Vec::new(),
        }
    }

    fn mirror_ride(phase: &str, free_ride: bool) -> ClusterRideView {
        ClusterRideView {
            ride_id: "ride-mirror".to_owned(),
            phase: phase.to_owned(),
            host_device_id: "host-1".to_owned(),
            host_device_name: Some("Pixel 8".to_owned()),
            plan_json: None,
            block_index: Some(0),
            block_label: Some("Sweet Spot".to_owned()),
            repeat_index: None,
            started_at_ms: None,
            elapsed_ms: 12_000,
            remaining_ms: 872_000,
            block_remaining_ms: 151_000,
            free_ride,
            target_w: Some(258),
            control_mode: "erg".to_owned(),
            scale_percent: 100,
            ftp_w: 200,
            start_scale_percent: 100,
            effective_ftp_w: 200,
            can_scale_up: true,
            can_scale_down: true,
            gear_level: None,
            desired: std::collections::BTreeMap::new(),
            metrics: crate::cluster_session::ClusterRideMetricsView {
                power_w: Some(245),
                power_age_ms: Some(500),
                heart_rate_bpm: Some(142),
                heart_rate_age_ms: Some(500),
                cadence_rpm: Some(88),
                cadence_age_ms: Some(500),
                power_via: Some("Pixel 8".to_owned()),
                heart_rate_via: Some("Pixel 8".to_owned()),
            },
            graph: Vec::new(),
            seq: 1,
            tick: 1,
            now_ms: Some(12_000),
        }
    }

    fn mirror_session(role: SessionMemberRole, held: bool) -> ClusterSessionView {
        ClusterSessionView {
            session_id: "session-1".to_owned(),
            ride_id: Some("ride-mirror".to_owned()),
            role,
            fence: 1,
            quorum: crate::cluster_session::ClusterSessionQuorumView {
                members: 2,
                quorum: 1,
                held,
                pair: true,
            },
            members: vec![
                crate::cluster_session::ClusterSessionMemberView {
                    device_id: "host-1".to_owned(),
                    name: "Pixel 8".to_owned(),
                    platform: ClusterPlatform::Phone,
                    role: SessionMemberRole::Main,
                    presence: sb_domain::Presence::Current,
                    transport: sb_ports::ClusterTransportKind::Wifi,
                    owns: Vec::new(),
                    display_only: false,
                },
                crate::cluster_session::ClusterSessionMemberView {
                    device_id: "own-1".to_owned(),
                    name: "Laptop".to_owned(),
                    platform: ClusterPlatform::Laptop,
                    role: SessionMemberRole::Mirrored,
                    presence: sb_domain::Presence::Current,
                    transport: sb_ports::ClusterTransportKind::Wifi,
                    owns: Vec::new(),
                    display_only: false,
                },
            ],
            leases: Vec::new(),
            reconnecting: false,
            record_only: false,
            known: Vec::new(),
            notice: None,
        }
    }

    /// PLT-22, CLU-10: a mirrored ride exposes the same snapshot the owner
    /// does — the host's values unchanged, the Mirrored state word, the
    /// controlling device, and Pause/Continue while the session is actable.
    #[test]
    fn issue699_a_mirrored_cluster_ride_exposes_the_same_snapshot() {
        let view = mirror_view(
            &mirror_ride("running", false),
            &mirror_session(SessionMemberRole::Mirrored, true),
        )
        .expect("a running mirror ride has a view");
        assert_eq!(
            view.role,
            LiveRole::Mirror {
                controlled_by: "Pixel 8 · phone".to_owned()
            }
        );
        assert!(!view.paused);
        assert_eq!(view.power, Metric::Value(245));
        assert_eq!(view.cadence, Metric::Value(88));
        assert_eq!(view.heart_rate, Metric::Value(142));
        assert_eq!(view.target_w, Some(258));
        assert_eq!(view.block.as_deref(), Some("Sweet Spot"));
        assert_eq!(view.action, Some(LiveAction::Pause));
        let notification = render(&view, None);
        assert_eq!(notification.title, "Mirrored · Sweet Spot");
        assert_eq!(notification.text, "245 W of 258 W · 2:31 left");
        assert_eq!(
            notification.lines[2], "Interval left 2:31 · Workout left 14:32",
            "issue 699: each clock slot shows its own clock, not the workout clock twice"
        );
        assert_eq!(
            notification.summary.as_deref(),
            Some("Controlled by Pixel 8 · phone")
        );

        let paused = mirror_view(
            &mirror_ride("paused", false),
            &mirror_session(SessionMemberRole::Mirrored, true),
        )
        .expect("a paused mirror ride has a view");
        assert!(paused.paused);
        assert_eq!(paused.action, Some(LiveAction::Resume));
        let paused_notification = render(&paused, None);
        assert_eq!(
            paused_notification.text,
            "Interval left 2:31 · Workout left 14:32"
        );
        assert_eq!(
            paused_notification.lines[2],
            "Interval left 2:31 · Workout left 14:32"
        );
        assert_eq!(
            paused.interval_remaining_ms, 151_000,
            "issue 699: the interval slot carries the block clock"
        );
        assert_eq!(
            paused.workout_remaining_ms, 872_000,
            "issue 699: the workout slot carries the workout clock"
        );
        assert!(
            mirror_view(
                &mirror_ride("finished", false),
                &mirror_session(SessionMemberRole::Mirrored, true)
            )
            .is_none()
        );
        assert!(
            mirror_view(
                &mirror_ride("discarded", false),
                &mirror_session(SessionMemberRole::Mirrored, true)
            )
            .is_none(),
            "issue 735: a discarded ride is no live mirror"
        );
    }

    /// CLU-10: a stale mirrored sample is the word `stale`; a missing one is
    /// `N.A.`; a session without quorum or a display-only role offers no
    /// action.
    #[test]
    fn mirror_view_marks_stale_and_offers_no_action_when_not_actable() {
        let mut ride = mirror_ride("running", false);
        ride.metrics.power_age_ms = Some(2_500);
        ride.metrics.cadence_rpm = None;
        let view = mirror_view(&ride, &mirror_session(SessionMemberRole::Mirrored, true)).unwrap();
        assert_eq!(view.power, Metric::Stale);
        assert_eq!(view.cadence, Metric::Missing);

        let no_quorum =
            mirror_view(&ride, &mirror_session(SessionMemberRole::Mirrored, false)).unwrap();
        assert_eq!(no_quorum.action, None);
        let joining =
            mirror_view(&ride, &mirror_session(SessionMemberRole::Joining, true)).unwrap();
        assert_eq!(joining.action, None);
        let display_only =
            mirror_view(&ride, &mirror_session(SessionMemberRole::DisplayOnly, true)).unwrap();
        assert_eq!(display_only.action, None);
    }

    /// Design S7: the mirror's session notices `no_eligible_main` and
    /// `quorum_loss` override the text with the two short words; other kinds
    /// do not.
    #[test]
    fn mirror_view_uses_the_two_short_session_notice_words() {
        let mut session = mirror_session(SessionMemberRole::Mirrored, true);
        session.notice = Some(crate::cluster_session::ClusterSessionNoticeView {
            kind: SessionNoticeKind::NoEligibleMain,
            severity: sb_ports::NoticeSeverity::Warning,
            at_ms: 1,
        });
        let view = mirror_view(&mirror_ride("running", false), &session).unwrap();
        assert_eq!(view.notice.as_deref(), Some("No eligible Main"));
        let mut session = mirror_session(SessionMemberRole::Mirrored, true);
        session.notice = Some(crate::cluster_session::ClusterSessionNoticeView {
            kind: SessionNoticeKind::QuorumLoss,
            severity: sb_ports::NoticeSeverity::Warning,
            at_ms: 1,
        });
        assert_eq!(
            mirror_view(&mirror_ride("running", false), &session)
                .unwrap()
                .notice
                .as_deref(),
            Some("No quorum")
        );
        let mut session = mirror_session(SessionMemberRole::Mirrored, true);
        session.notice = Some(crate::cluster_session::ClusterSessionNoticeView {
            kind: SessionNoticeKind::LinkStep,
            severity: sb_ports::NoticeSeverity::Info,
            at_ms: 1,
        });
        assert_eq!(
            mirror_view(&mirror_ride("running", false), &session)
                .unwrap()
                .notice,
            None
        );
    }

    /// CLU-10, Design S6: a mirror press enters pending (inert `Pause…`), the
    /// phase change applies it, 5 s without the change shows `Not applied`
    /// for 5 s, and a second press while pending is ignored.
    #[test]
    fn the_mirror_tracker_renders_pending_applied_and_not_applied() {
        let mut tracker = MirrorNotificationTracker::new();
        let running = mirror_view(
            &mirror_ride("running", false),
            &mirror_session(SessionMemberRole::Mirrored, true),
        );
        let paused = mirror_view(
            &mirror_ride("paused", false),
            &mirror_session(SessionMemberRole::Mirrored, true),
        );
        assert!(tracker.press(LiveAction::Pause, 1_000));
        assert!(
            !tracker.press(LiveAction::Pause, 1_100),
            "a second press is ignored"
        );
        let pending = tracker.observe(running.as_ref(), 1_000).expect("pending");
        assert_eq!(pending.action, None);
        assert_eq!(pending.action_label.as_deref(), Some("Pause…"));
        let applied = tracker.observe(paused.as_ref(), 2_000).expect("applied");
        assert_eq!(applied.action, Some(NotificationAction::Resume));
        assert_eq!(applied.action_label.as_deref(), Some("Continue"));
        assert!(!tracker.is_pending());

        // A press that is never applied: 5 s pending, then Not applied for 5 s.
        assert!(tracker.press(LiveAction::Resume, 10_000));
        let still_pending = tracker.observe(paused.as_ref(), 14_000).expect("pending");
        assert_eq!(still_pending.action_label.as_deref(), Some("Continue…"));
        let not_applied = tracker
            .observe(paused.as_ref(), 15_000)
            .expect("not applied");
        assert_eq!(not_applied.summary.as_deref(), Some("Not applied"));
        assert_eq!(not_applied.action, Some(NotificationAction::Resume));
        let still_not_applied = tracker.observe(paused.as_ref(), 19_000).expect("window");
        assert_eq!(still_not_applied.summary.as_deref(), Some("Not applied"));
        let reverted = tracker
            .observe(paused.as_ref(), 20_000)
            .expect("role summary");
        assert_eq!(
            reverted.summary.as_deref(),
            Some("Controlled by Pixel 8 · phone")
        );

        // No ride clears everything.
        assert!(tracker.observe(None, 21_000).is_none());
        assert!(!tracker.is_pending());
    }
}
