//! The Race Mode notice record and its lifecycle (NTC-01, NTC-03, NTC-04;
//! requirements §9.5, §9.6, §9.7).
//!
//! A notice is three things that must not be confused:
//!
//! * the **announcement** — the record itself, over the live screen, carrying
//!   severity, cause, phase (warm-up or after the first interval), the tone
//!   flag, actionability, the fixed action slots the control mode offers
//!   (`pause` first, then `sim` in ERG only — NTC-04, [`notice_action_slots`])
//!   and the lifecycle state;
//! * the **8 s cooldown** — the announcement ends `NOTICE_COOLDOWN_MS` after it
//!   was raised, without any tap. The deadline is fixed at raise time:
//!   [`NoticeBook::reopen`] refuses to restart an announcement that is still
//!   visible, and no other call moves it. An announcement that ends this way
//!   leaves a [`NoticeLogEvent::AnnouncementCleared`] row (`cleared
//!   automatically`) in the notice log;
//! * the **standing state** — a condition that outlasts its announcement. It
//!   reads the same record, has no cooldown of its own, carries no action
//!   slots and is removed only when the condition clears (the notice resolves)
//!   or the ride ends ([`NoticeBook::end_ride`]).
//!
//! A **standing-only** condition (a sensor source that stopped sending,
//! NTC-01, §9.5) raises its record without any announcement: no cooldown at
//! raise (`expires_at == raised_at`), no tone, no action slots, never escalated
//! and never expired by [`NoticeBook::expire`]. It is a standing state from the
//! first millisecond and is removed only when the source sends again. A tap
//! reopens it as an ordinary 8 s announcement ([`NoticeBook::reopen`]).
//!
//! Reopening a standing notice is a new *occurrence* of the same record: the
//! `raised_at`/`expires_at` pair moves and the new announcement gets its own
//! 8 s. The record stays open until the fault resolves (automatic
//! acknowledgement on restoration, §9.8) — a cleared fault does not reopen a
//! notice that was already acknowledged.
//!
//! The module is clock-free: callers pass ride-relative [`Millis`].

use crate::device::{DeviceId, Metric};
use crate::mode::ControlMode;
use crate::plan::{Plan, SegmentKind};
use crate::ride::Millis;
use crate::setpoint::Fault;
use crate::workout::Watt;

/// NTC-01: every announcement ends 8 s after it was raised, at every
/// severity, without any tap.
pub const NOTICE_COOLDOWN_MS: i64 = 8_000;

/// The fixed action slots of an actionable notice (NTC-04): Pause first, Sim
/// second in ERG. The order is emphasis and never changes; the slots appear
/// only when the fault is not recoverable, and only the ones that do
/// something in the control mode ([`notice_action_slots`]).
pub const NOTICE_PRIMARY_ACTION: NoticeAction = NoticeAction::Pause;
pub const NOTICE_SECONDARY_ACTION: NoticeAction = NoticeAction::Sim;

/// The severity word of a notice (NTC-01: one level in v1 — `warning`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NoticeSeverity {
    Info,
    Success,
    #[default]
    Warning,
    Danger,
}

impl NoticeSeverity {
    pub fn word(self) -> &'static str {
        match self {
            NoticeSeverity::Info => "info",
            NoticeSeverity::Success => "success",
            NoticeSeverity::Warning => "warning",
            NoticeSeverity::Danger => "danger",
        }
    }
}

/// NTC-03 / §9.5: `warmup` before the first work segment has begun, else
/// `work` (the requirement's `after_first_interval`). Evaluated when the
/// notice is raised and frozen for the life of the notice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoticePhase {
    Warmup,
    Work,
}

impl NoticePhase {
    pub fn word(self) -> &'static str {
        match self {
            NoticePhase::Warmup => "warmup",
            NoticePhase::Work => "work",
        }
    }
}

/// §9.7: whether the notice offers actions. Neither state ever reorders or
/// resizes a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoticeActionability {
    /// C2 true: no action group at all — the notice and the retry only.
    Recoverable,
    /// C2 false: the fixed slots the control mode offers — Pause then Sim in
    /// ERG, Pause alone in SIM (NTC-04).
    Actionable,
}

impl NoticeActionability {
    pub fn word(self) -> &'static str {
        match self {
            NoticeActionability::Recoverable => "recoverable",
            NoticeActionability::Actionable => "actionable",
        }
    }
}

/// The two actions of an actionable notice, in fixed slot order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoticeAction {
    Pause,
    Sim,
}

impl NoticeAction {
    pub fn word(self) -> &'static str {
        match self {
            NoticeAction::Pause => "pause",
            NoticeAction::Sim => "sim",
        }
    }

    /// NTC-04, NFR-30, §9.7 — "a notice offers only actions that do something in
    /// the current control mode": Pause stops the workout clock in every mode;
    /// Sim switches the ride to SIM, so in SIM it would be the no-op and is
    /// never offered.
    pub const fn available_in(self, mode: ControlMode) -> bool {
        match (self, mode) {
            (NoticeAction::Pause, _) => true,
            (NoticeAction::Sim, ControlMode::Erg) => true,
            (NoticeAction::Sim, ControlMode::Sim) => false,
        }
    }
}

/// The action slots a notice offers (§9.7, NTC-04, NFR-30): Pause, and — only
/// where it does something — Sim as the secondary slot. The order is emphasis
/// and never changes; `secondary` is `None` in SIM.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoticeActionSlots {
    pub primary: NoticeAction,
    pub secondary: Option<NoticeAction>,
}

impl NoticeActionSlots {
    /// The slots in the fixed order, primary first.
    pub fn iter(self) -> impl Iterator<Item = NoticeAction> {
        std::iter::once(self.primary).chain(self.secondary)
    }

    /// How many slots the notice offers: two in ERG, one in SIM.
    pub fn count(self) -> usize {
        if self.secondary.is_some() { 2 } else { 1 }
    }

    /// True iff `action` is one of the offered slots.
    pub fn contains(self, action: NoticeAction) -> bool {
        self.iter().any(|slot| slot == action)
    }
}

/// NTC-04, NFR-30, §9.7 — "a notice offers only actions that do something in
/// the current control mode". An actionable notice offers the fixed slots
/// `pause` then `sim` in ERG and only `pause` in SIM (Sim there would be the
/// no-op); a recoverable notice offers no action group at all.
pub const fn notice_action_slots(
    control_mode: ControlMode,
    recoverable: bool,
) -> Option<NoticeActionSlots> {
    if recoverable {
        return None;
    }
    Some(NoticeActionSlots {
        primary: NOTICE_PRIMARY_ACTION,
        secondary: if NOTICE_SECONDARY_ACTION.available_in(control_mode) {
            Some(NOTICE_SECONDARY_ACTION)
        } else {
            None
        },
    })
}

/// §9.5 lifecycle: `raised` → `escalated` when a recoverable fault stops being
/// recoverable → `acknowledged` when the athlete activates an action or the
/// system acknowledges on restoration → `resolved` when the target is
/// confirmed or the mode change is in effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoticeState {
    Raised,
    Escalated,
    Acknowledged,
    Resolved,
}

impl NoticeState {
    pub fn word(self) -> &'static str {
        match self {
            NoticeState::Raised => "raised",
            NoticeState::Escalated => "escalated",
            NoticeState::Acknowledged => "acknowledged",
            NoticeState::Resolved => "resolved",
        }
    }
}

/// Who acknowledged the notice (§9.5): the athlete's action or the system's
/// automatic acknowledgement on restoration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoticeAcknowledgedBy {
    Athlete,
    System,
}

impl NoticeAcknowledgedBy {
    pub fn word(self) -> &'static str {
        match self {
            NoticeAcknowledgedBy::Athlete => "athlete",
            NoticeAcknowledgedBy::System => "system",
        }
    }
}

/// §9.5 `announcement`: visible, or ended by the cooldown (`cleared
/// automatically`). The record itself stays open either way.
///
/// `StandingOnly` is the third form a record can start in: a condition that
/// raises no announcement at all (a sensor source that stopped sending,
/// NTC-01) — no dialog, no tone, no 8 s deadline. It becomes `Visible` only
/// when the athlete taps the standing row and reopens it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoticeAnnouncement {
    Visible,
    ClearedAutomatically,
    StandingOnly,
}

impl NoticeAnnouncement {
    /// The word the notice log writes; `cleared automatically` is the literal
    /// NTC-01 asks for.
    pub fn word(self) -> &'static str {
        match self {
            NoticeAnnouncement::Visible => "visible",
            NoticeAnnouncement::ClearedAutomatically => "cleared automatically",
            NoticeAnnouncement::StandingOnly => "standing only",
        }
    }
}

/// The source a standing-only notice is about: one non-control device that
/// stopped sending the displayed metrics it supplies (NTC-01, LIVE-06). One
/// record per device, never one per metric.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeSource {
    pub device: DeviceId,
    /// The device's display name at raise time (its id when it has none).
    pub name: String,
    /// The displayed metrics this device's readings are stale for, in the
    /// fixed DEV-04 order (power, cadence, heart rate).
    pub metrics: Vec<Metric>,
}

impl NoticeSource {
    pub fn new(device: DeviceId, name: impl Into<String>, metrics: Vec<Metric>) -> Self {
        Self {
            device,
            name: name.into(),
            metrics,
        }
    }
}

/// What a notice is about: an ERG fault code (§9.3), a source that stopped
/// sending (§9.5 sensor stale), or the OS having suspended the radio stack
/// mid-ride (PLT-22, DEV-06).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeCause {
    Fault(Fault),
    SourceStale(NoticeSource),
    /// The OS suspended the radio stack mid-ride (PLT-22, DEV-06,
    /// D-APK-12 (7)): Bluetooth was turned off or the app slept in the
    /// background and the sources went silent. One standing-only record per
    /// ride — raised by the session on the suspension and resolved by the
    /// resume or the ride end.
    StackSuspended,
}

impl NoticeCause {
    /// The ERG fault code, when this is a fault notice.
    pub fn fault(&self) -> Option<Fault> {
        match self {
            NoticeCause::Fault(fault) => Some(*fault),
            NoticeCause::SourceStale(_) | NoticeCause::StackSuspended => None,
        }
    }

    pub fn is_fault(&self) -> bool {
        matches!(self, NoticeCause::Fault(_))
    }
}

/// One notice log row: a transition of the notice state machine (ERG-04's
/// notice transitions; BE-20 exports this log). `word()` is the stable word of
/// the transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeLogEvent {
    Raised,
    Reopened,
    Escalated,
    Acknowledged {
        by: NoticeAcknowledgedBy,
    },
    Resolved,
    /// NTC-01: the 8 s cooldown ended the announcement without a tap.
    AnnouncementCleared,
}

impl NoticeLogEvent {
    pub fn word(self) -> &'static str {
        match self {
            NoticeLogEvent::Raised => "raised",
            NoticeLogEvent::Reopened => "reopened",
            NoticeLogEvent::Escalated => "escalated",
            NoticeLogEvent::Acknowledged { by } => match by {
                NoticeAcknowledgedBy::Athlete => "acknowledged athlete",
                NoticeAcknowledgedBy::System => "acknowledged system",
            },
            NoticeLogEvent::Resolved => "resolved",
            NoticeLogEvent::AnnouncementCleared => "cleared automatically",
        }
    }
}

/// One row of the notice log: when, which notice and what happened. Timestamps
/// are ride-relative (the 8 s clear is logged at the deadline itself, even if
/// it is observed a poll later).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeLogEntry {
    pub at: Millis,
    pub notice_id: String,
    pub event: NoticeLogEvent,
}

/// One notice record (§9.5's field set, minus the UI copy).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub id: String,
    pub severity: NoticeSeverity,
    /// Fault code from §9.3, or the source that stopped sending.
    pub cause: NoticeCause,
    pub phase: NoticePhase,
    /// True iff `phase = warmup` and audio was enabled when the notice was
    /// raised (NTC-03); frozen with the phase for the life of the notice.
    pub tone: bool,
    pub actionability: NoticeActionability,
    /// Slot 1 and slot 2, only while actionable (NTC-04).
    pub primary_action: Option<NoticeAction>,
    pub secondary_action: Option<NoticeAction>,
    pub target_w: Watt,
    pub measured_w: Option<Watt>,
    pub attempts: u32,
    pub block_index: u32,
    /// Ride-relative time the current announcement occurrence was raised.
    pub raised_at: Millis,
    pub escalated_at: Option<Millis>,
    pub acknowledged_at: Option<Millis>,
    pub acknowledged_by: Option<NoticeAcknowledgedBy>,
    pub state: NoticeState,
    /// `raised_at + 8 s`, fixed at raise time; no tap, dialog or setting moves
    /// it. A reopened occurrence gets a new pair.
    pub expires_at: Millis,
    pub announcement: NoticeAnnouncement,
    /// How many announcement occurrences this record has had: 1 at raise, +1
    /// per reopen.
    pub occurrences: u32,
}

impl Notice {
    /// A notice record is open until its condition clears (resolves).
    pub fn is_open(&self) -> bool {
        self.state != NoticeState::Resolved
    }

    /// The standing state (NTC-01): carried by the same open record after its
    /// announcement clears, removed only when the condition clears (state
    /// `resolved`) or the ride ends. No cooldown of its own, no action slots.
    pub fn is_standing(&self) -> bool {
        self.is_open()
    }

    /// The action slots the notice offers while actionable, in the fixed order
    /// Pause then Sim — in SIM only Pause ([`NoticeActionSlots`]); `None` while
    /// recoverable (no action group at all, NTC-04, NFR-30).
    pub fn action_slots(&self) -> Option<NoticeActionSlots> {
        self.primary_action.map(|primary| NoticeActionSlots {
            primary,
            secondary: self.secondary_action,
        })
    }

    /// Write the slots the notice offers, exactly as [`notice_action_slots`]
    /// decided them; `None` withdraws the action group.
    fn apply_slots(&mut self, slots: Option<NoticeActionSlots>) {
        let (primary, secondary) = match slots {
            Some(slots) => (Some(slots.primary), slots.secondary),
            None => (None, None),
        };
        self.primary_action = primary;
        self.secondary_action = secondary;
    }

    /// True while the 8 s announcement of the current occurrence is still on
    /// screen at `at`.
    pub fn announcement_visible_at(&self, at: Millis) -> bool {
        self.announcement == NoticeAnnouncement::Visible && at < self.expires_at
    }
}

/// What raises a notice: the ERG fault decided by the ERG path (or the source
/// that stopped sending) and the frozen context at raise time (§9.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeSpec {
    pub at: Millis,
    pub cause: NoticeCause,
    pub severity: NoticeSeverity,
    pub phase: NoticePhase,
    pub audio_enabled: bool,
    pub recoverable: bool,
    /// The control mode in force when the notice is raised (NTC-04, NFR-30):
    /// the slot rule [`notice_action_slots`] reads it — Sim is an ERG-only
    /// slot.
    pub mode: ControlMode,
    /// `true` raises an announcing notice (8 s cooldown, tone in warm-up);
    /// `false` raises a standing-only record that never announces on its own
    /// (`expires_at == at`, no tone, no `cleared automatically`).
    pub announce: bool,
    pub target_w: Watt,
    pub measured_w: Option<Watt>,
    pub attempts: u32,
    pub block_index: u32,
}

/// The notice record store of one ride: the open and resolved notices plus the
/// transition log (§9.5, NTC-01).
#[derive(Debug, Clone, Default)]
pub struct NoticeBook {
    notices: Vec<Notice>,
    log: Vec<NoticeLogEntry>,
    next_seq: u64,
}

impl NoticeBook {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every notice record of the ride in raise order, including resolved
    /// ones (the snapshot's notice list; a resolved record is inactive).
    pub fn notices(&self) -> &[Notice] {
        &self.notices
    }

    /// The notice transition log, oldest first. An announcement ended by the
    /// cooldown leaves [`NoticeLogEvent::AnnouncementCleared`] here with the
    /// word `cleared automatically` (NTC-01).
    pub fn log(&self) -> &[NoticeLogEntry] {
        &self.log
    }

    pub fn get(&self, notice_id: &str) -> Option<&Notice> {
        self.notices.iter().find(|notice| notice.id == notice_id)
    }

    /// The open notice record, if any (the first open one, in raise order).
    pub fn open_notice(&self) -> Option<&Notice> {
        self.notices.iter().find(|notice| notice.is_open())
    }

    /// Every open notice record, in raise order. Two conditions can stand at
    /// once: an ERG fault notice and a source that stopped sending.
    pub fn open_notices(&self) -> Vec<&Notice> {
        self.notices
            .iter()
            .filter(|notice| notice.is_open())
            .collect()
    }

    /// The open notice record with this id, if one is open.
    pub fn open_notice_by_id(&self, notice_id: &str) -> Option<&Notice> {
        self.notices
            .iter()
            .find(|notice| notice.is_open() && notice.id == notice_id)
    }

    /// The first open ERG fault notice, if any. The fault raise gate asks this
    /// — a standing sensor notice beside it never blocks a fault notice.
    pub fn open_fault_notice(&self) -> Option<&Notice> {
        self.notices
            .iter()
            .find(|notice| notice.is_open() && notice.cause.is_fault())
    }

    /// The open standing-only notice of `device`, if any.
    pub fn open_source_notice(&self, device: &DeviceId) -> Option<&Notice> {
        self.notices.iter().find(|notice| {
            notice.is_open()
                && matches!(&notice.cause, NoticeCause::SourceStale(source) if &source.device == device)
        })
    }

    /// The open standing notice that the OS suspended the radio stack, if any
    /// (PLT-22, DEV-06). One record per ride, never one per source.
    pub fn open_stack_suspended_notice(&self) -> Option<&Notice> {
        self.notices
            .iter()
            .find(|notice| notice.is_open() && notice.cause == NoticeCause::StackSuspended)
    }

    /// Raise a notice: an announcing notice's deadline is `at + 8 s`, fixed
    /// here; a standing-only one (`announce = false`) starts with
    /// `expires_at == raised_at`, no tone and no visible announcement.
    /// `recoverable` decides the actionability and the fixed slots; `phase`
    /// and `tone` are frozen for the record's life. Returns the notice id.
    pub fn raise(&mut self, spec: NoticeSpec) -> String {
        self.next_seq += 1;
        let id = match &spec.cause {
            NoticeCause::Fault(fault) => format!("erg-{}-{}", fault.as_str(), self.next_seq),
            NoticeCause::SourceStale(source) => {
                format!("source-{}-{}", source.device.as_str(), self.next_seq)
            }
            NoticeCause::StackSuspended => format!("radio-suspended-{}", self.next_seq),
        };
        let tone = spec.announce && spec.phase == NoticePhase::Warmup && spec.audio_enabled;
        let slots = notice_action_slots(spec.mode, spec.recoverable);
        let actionability = if slots.is_some() {
            NoticeActionability::Actionable
        } else {
            NoticeActionability::Recoverable
        };
        let (primary_action, secondary_action) = match slots {
            Some(slots) => (Some(slots.primary), slots.secondary),
            None => (None, None),
        };
        let (expires_at, announcement) = if spec.announce {
            (
                spec.at.saturating_add(NOTICE_COOLDOWN_MS),
                NoticeAnnouncement::Visible,
            )
        } else {
            (spec.at, NoticeAnnouncement::StandingOnly)
        };
        self.notices.push(Notice {
            id: id.clone(),
            severity: spec.severity,
            cause: spec.cause,
            phase: spec.phase,
            tone,
            actionability,
            primary_action,
            secondary_action,
            target_w: spec.target_w,
            measured_w: spec.measured_w,
            attempts: spec.attempts.max(1),
            block_index: spec.block_index,
            raised_at: spec.at,
            escalated_at: None,
            acknowledged_at: None,
            acknowledged_by: None,
            state: NoticeState::Raised,
            expires_at,
            announcement,
            occurrences: 1,
        });
        self.log.push(NoticeLogEntry {
            at: spec.at,
            notice_id: id.clone(),
            event: NoticeLogEvent::Raised,
        });
        id
    }

    /// End every announcement whose 8 s deadline has been reached at `at`
    /// (ride time), leaving `cleared automatically` in the log at the deadline
    /// itself. The record stays open as the standing state. A resolved notice
    /// is left alone: its announcement ended because the condition cleared,
    /// not by the cooldown. Returns how many occurrences cleared.
    pub fn expire(&mut self, at: Millis) -> usize {
        let mut cleared = 0;
        let mut entries = Vec::new();
        for notice in &mut self.notices {
            if notice.state == NoticeState::Resolved {
                continue;
            }
            if notice.announcement == NoticeAnnouncement::Visible && at >= notice.expires_at {
                notice.announcement = NoticeAnnouncement::ClearedAutomatically;
                entries.push(NoticeLogEntry {
                    at: notice.expires_at,
                    notice_id: notice.id.clone(),
                    event: NoticeLogEvent::AnnouncementCleared,
                });
                cleared += 1;
            }
        }
        self.log.extend(entries);
        cleared
    }

    /// Re-evaluate C2 on every device state change (§9.7): a recoverable
    /// notice whose fault stops being recoverable escalates in place — same
    /// id, phase, tone and deadline — and reveals the slots `mode` offers
    /// ([`notice_action_slots`]: Pause then Sim in ERG, Pause only in SIM)
    /// without reordering or re-raising. When C2 holds again the slots are
    /// withdrawn again; `escalated` stays the record's history. An actionable
    /// notice follows the control mode too: the Sim slot is withdrawn in SIM
    /// and returns in ERG, with no transition logged. Only ERG fault notices
    /// escalate: a source that stopped sending stays `recoverable` with no
    /// action slots (NTC-04, NFR-30, §9.7).
    pub fn evaluate_actionability(&mut self, at: Millis, mode: ControlMode, recoverable: bool) {
        let mut entries = Vec::new();
        for notice in &mut self.notices {
            if !notice.is_open() || !notice.cause.is_fault() {
                continue;
            }
            let slots = notice_action_slots(mode, recoverable);
            let escalating =
                slots.is_some() && notice.actionability == NoticeActionability::Recoverable;
            notice.apply_slots(slots);
            notice.actionability = if slots.is_some() {
                NoticeActionability::Actionable
            } else {
                NoticeActionability::Recoverable
            };
            if escalating && notice.state == NoticeState::Raised {
                notice.state = NoticeState::Escalated;
                notice.escalated_at = Some(at);
                entries.push(NoticeLogEntry {
                    at,
                    notice_id: notice.id.clone(),
                    event: NoticeLogEvent::Escalated,
                });
            }
        }
        self.log.extend(entries);
    }

    /// The athlete activated an action inside the notice (§9.5): the notice is
    /// acknowledged but stays open until its condition clears. A repeated
    /// acknowledgement is a no-op (no second log row).
    pub fn acknowledge(&mut self, at: Millis, notice_id: &str, by: NoticeAcknowledgedBy) -> bool {
        let Some(notice) = self
            .notices
            .iter_mut()
            .find(|notice| notice.id == notice_id)
        else {
            return false;
        };
        if !notice.is_open() || notice.acknowledged_at.is_some() {
            return false;
        }
        notice.acknowledged_at = Some(at);
        notice.acknowledged_by = Some(by);
        notice.state = NoticeState::Acknowledged;
        self.log.push(NoticeLogEntry {
            at,
            notice_id: notice_id.to_owned(),
            event: NoticeLogEvent::Acknowledged { by },
        });
        true
    }

    /// Close the notice whose condition cleared (§9.8): the system
    /// acknowledges it if nobody did and resolves it. The standing state and
    /// the announcement are gone with it.
    pub fn resolve_by_system(&mut self, at: Millis, notice_id: &str) -> bool {
        let Some(notice) = self
            .notices
            .iter_mut()
            .find(|notice| notice.id == notice_id)
        else {
            return false;
        };
        if !notice.is_open() {
            return false;
        }
        if notice.acknowledged_at.is_none() {
            notice.acknowledged_at = Some(at);
            notice.acknowledged_by = Some(NoticeAcknowledgedBy::System);
            self.log.push(NoticeLogEntry {
                at,
                notice_id: notice_id.to_owned(),
                event: NoticeLogEvent::Acknowledged {
                    by: NoticeAcknowledgedBy::System,
                },
            });
        }
        notice.state = NoticeState::Resolved;
        self.log.push(NoticeLogEntry {
            at,
            notice_id: notice_id.to_owned(),
            event: NoticeLogEvent::Resolved,
        });
        true
    }

    /// Resolve every open notice raised for `fault` (a BE-10 cleared or
    /// resolved fault closes its notice automatically, §9.8).
    pub fn resolve_fault(&mut self, at: Millis, fault: Fault) -> usize {
        let ids: Vec<String> = self
            .notices
            .iter()
            .filter(|notice| notice.is_open() && notice.cause == NoticeCause::Fault(fault))
            .map(|notice| notice.id.clone())
            .collect();
        let mut closed = 0;
        for id in ids {
            // The id is an open notice of this condition: count the answer.
            closed += usize::from(self.resolve_by_system(at, &id));
        }
        closed
    }

    /// Resolve the standing source notice of `device` (its first fresh sample
    /// arrived, NTC-01): `acknowledged system` + `resolved`, the standing state
    /// and the record are gone. A second loss later raises a new record with a
    /// new id; this one stays resolved. Returns how many notices closed.
    pub fn resolve_source_stale(&mut self, at: Millis, device: &DeviceId) -> usize {
        let ids: Vec<String> = self
            .notices
            .iter()
            .filter(|notice| {
                notice.is_open()
                    && matches!(&notice.cause, NoticeCause::SourceStale(source) if &source.device == device)
            })
            .map(|notice| notice.id.clone())
            .collect();
        let mut closed = 0;
        for id in ids {
            // The id is an open notice of this condition: count the answer.
            closed += usize::from(self.resolve_by_system(at, &id));
        }
        closed
    }

    /// Resolve the standing suspended-radio notice (PLT-22, DEV-06): the
    /// radio is back (`note_os_resumed`) or the ride ended — `acknowledged
    /// system` + `resolved`, the standing state and the record are gone; the
    /// next suspension raises a new record with its own id. Returns how many
    /// notices closed.
    pub fn resolve_stack_suspended(&mut self, at: Millis) -> usize {
        let ids: Vec<String> = self
            .notices
            .iter()
            .filter(|notice| notice.is_open() && notice.cause == NoticeCause::StackSuspended)
            .map(|notice| notice.id.clone())
            .collect();
        let mut closed = 0;
        for id in ids {
            // The id is an open notice of this condition: count the answer.
            closed += usize::from(self.resolve_by_system(at, &id));
        }
        closed
    }

    /// Reopen a standing notice as a new occurrence with its own 8 s (NTC-01):
    /// the same record gets `raised_at = at`, `expires_at = at + 8 s` and a
    /// visible announcement; a standing-only record (never announced at raise)
    /// is reopened this way too. While an announcement is still visible the
    /// deadline is fixed and a tap never restarts or extends it, so this
    /// returns `false` and changes nothing. A resolved or unknown notice is
    /// not reopenable.
    pub fn reopen(&mut self, at: Millis, notice_id: &str) -> bool {
        let Some(notice) = self
            .notices
            .iter_mut()
            .find(|notice| notice.id == notice_id)
        else {
            return false;
        };
        if !notice.is_open() {
            return false;
        }
        if notice.announcement == NoticeAnnouncement::Visible && at < notice.expires_at {
            return false;
        }
        notice.raised_at = at;
        notice.expires_at = at.saturating_add(NOTICE_COOLDOWN_MS);
        notice.announcement = NoticeAnnouncement::Visible;
        notice.occurrences += 1;
        self.log.push(NoticeLogEntry {
            at,
            notice_id: notice_id.to_owned(),
            event: NoticeLogEvent::Reopened,
        });
        true
    }

    /// Refresh the attempt count the notice text prints as the setpoint ladder
    /// runs (§9.5 `attempts`). Only fault notices carry a target and an
    /// attempt count; a standing source notice is left alone.
    pub fn refresh_attempts(&mut self, target: Watt, attempts: u32) {
        for notice in &mut self.notices {
            if notice.is_open() && notice.cause.is_fault() && notice.target_w == target {
                notice.attempts = attempts.max(1);
            }
        }
    }

    /// The ride ended (§9.2 rule 5): no notice outlives its ride. The live
    /// records are dropped (the standing state goes with them); the transition
    /// log keeps the ride's history, an unresolved notice recorded as such.
    pub fn end_ride(&mut self) {
        self.notices.clear();
    }
}

/// NTC-03 / §9.5: the notice phase at `ride_time_ms`. `warmup` while the
/// workout clock is before the first work segment has begun (the active
/// segment is warm-up, or no work segment has begun); `work` from the start
/// of the first work segment on — a template with no warm-up is `work` from
/// Start. Frozen by the caller when the notice is raised.
pub fn notice_phase(plan: &Plan, block_index: usize) -> NoticePhase {
    match plan
        .blocks
        .iter()
        .position(|block| block.kind == SegmentKind::Work)
    {
        Some(first_work) => {
            if block_index < first_work {
                NoticePhase::Warmup
            } else {
                NoticePhase::Work
            }
        }
        None => match plan.block(block_index).map(|block| block.kind) {
            Some(SegmentKind::Warmup) => NoticePhase::Warmup,
            _ => NoticePhase::Work,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{Segment, TargetSpec, TemplatePart, WorkoutId, WorkoutTemplate, build_plan};
    use crate::workout::Watt;

    fn watts(value: u16) -> Watt {
        Watt::new(value).unwrap()
    }

    fn t(ms: i64) -> Millis {
        Millis::from_millis(ms)
    }

    fn erg_slots() -> NoticeActionSlots {
        NoticeActionSlots {
            primary: NoticeAction::Pause,
            secondary: Some(NoticeAction::Sim),
        }
    }

    fn sim_slots() -> NoticeActionSlots {
        NoticeActionSlots {
            primary: NoticeAction::Pause,
            secondary: None,
        }
    }

    fn spec(at_ms: i64) -> NoticeSpec {
        NoticeSpec {
            at: t(at_ms),
            cause: NoticeCause::Fault(Fault::Deviation),
            severity: NoticeSeverity::Warning,
            phase: NoticePhase::Work,
            audio_enabled: true,
            recoverable: true,
            mode: ControlMode::Erg,
            announce: true,
            target_w: watts(200),
            measured_w: Some(watts(185)),
            attempts: 1,
            block_index: 1,
        }
    }

    fn source_spec(at_ms: i64, device: &str, metrics: Vec<Metric>) -> NoticeSpec {
        NoticeSpec {
            at: t(at_ms),
            cause: NoticeCause::SourceStale(NoticeSource::new(
                DeviceId::new(device),
                "Garmin HRM-Dual",
                metrics,
            )),
            severity: NoticeSeverity::Warning,
            phase: NoticePhase::Work,
            audio_enabled: true,
            recoverable: true,
            mode: ControlMode::Erg,
            announce: false,
            target_w: watts(0),
            measured_w: None,
            attempts: 1,
            block_index: 1,
        }
    }

    fn book_with(spec: NoticeSpec) -> (NoticeBook, String) {
        let mut book = NoticeBook::new();
        let id = book.raise(spec);
        (book, id)
    }

    #[test]
    fn the_announcement_ends_at_exactly_eight_seconds_and_logs_cleared_automatically() {
        let (mut book, id) = book_with(spec(1_000));
        let notice = book.get(&id).unwrap();
        assert_eq!(notice.raised_at, t(1_000));
        assert_eq!(notice.expires_at, t(9_000), "uniform 8 s deadline at raise");
        assert_eq!(notice.announcement, NoticeAnnouncement::Visible);
        assert!(notice.is_standing());

        // One millisecond before the deadline nothing has cleared.
        assert_eq!(book.expire(t(8_999)), 0);
        assert_eq!(
            book.get(&id).unwrap().announcement,
            NoticeAnnouncement::Visible
        );

        // Exactly at +8 000 ms the announcement clears itself, no tap.
        assert_eq!(book.expire(t(9_000)), 1);
        let notice = book.get(&id).unwrap();
        assert_eq!(
            notice.announcement,
            NoticeAnnouncement::ClearedAutomatically
        );
        assert!(
            notice.is_standing(),
            "the record stays open as the standing state"
        );
        assert_eq!(notice.state, NoticeState::Raised);
        let NoticeLogEntry {
            at,
            notice_id,
            event,
        } = book.log().last().unwrap();
        assert_eq!(*at, t(9_000), "logged at the deadline itself");
        assert_eq!(notice_id, &id);
        assert_eq!(event.word(), "cleared automatically");
        // Repeated polls log nothing twice.
        assert_eq!(book.expire(t(20_000)), 0);
        assert_eq!(
            book.log()
                .iter()
                .filter(|entry| entry.event == NoticeLogEvent::AnnouncementCleared)
                .count(),
            1
        );
    }

    #[test]
    fn the_deadline_is_fixed_and_a_reopen_while_visible_does_not_move_it() {
        let (mut book, id) = book_with(spec(1_000));
        // A tap while the announcement is visible is refused: no restart, no
        // extension.
        assert!(!book.reopen(t(5_000), &id));
        let notice = book.get(&id).unwrap();
        assert_eq!(notice.raised_at, t(1_000));
        assert_eq!(notice.expires_at, t(9_000));
        assert_eq!(notice.occurrences, 1);
    }

    #[test]
    fn the_tone_flag_is_only_a_warmup_notice_with_audio_enabled() {
        // Work phase: no tone even with audio on (NTC-03).
        let (book, id) = book_with(spec(0));
        assert!(!book.get(&id).unwrap().tone);

        let mut warm = spec(0);
        warm.phase = NoticePhase::Warmup;
        let (book, id) = book_with(warm.clone());
        assert!(book.get(&id).unwrap().tone, "warm-up with audio enabled");

        warm.audio_enabled = false;
        let (book, id) = book_with(warm);
        assert!(!book.get(&id).unwrap().tone, "audio disabled is silent");
    }

    #[test]
    fn a_recoverable_notice_escalates_in_place_and_reveals_the_fixed_slots() {
        let (mut book, id) = book_with(spec(1_000));
        let before = book.get(&id).unwrap().clone();
        assert_eq!(before.actionability, NoticeActionability::Recoverable);
        assert_eq!(
            before.action_slots(),
            None,
            "no action group while recoverable"
        );

        book.evaluate_actionability(t(4_000), ControlMode::Erg, false);
        let after = book.get(&id).unwrap().clone();
        assert_eq!(after.id, before.id);
        assert_eq!(after.raised_at, before.raised_at, "not re-raised");
        assert_eq!(after.expires_at, before.expires_at, "deadline not moved");
        assert_eq!(after.phase, before.phase);
        assert_eq!(after.tone, before.tone);
        assert_eq!(after.state, NoticeState::Escalated);
        assert_eq!(after.escalated_at, Some(t(4_000)));
        assert_eq!(after.actionability, NoticeActionability::Actionable);
        assert_eq!(
            after.action_slots(),
            Some(erg_slots()),
            "Pause then Sim, fixed order"
        );
        assert_eq!(after.primary_action, Some(NoticeAction::Pause));
        assert_eq!(after.secondary_action, Some(NoticeAction::Sim));

        // A second evaluation does not escalate again or reorder anything.
        book.evaluate_actionability(t(5_000), ControlMode::Erg, false);
        assert_eq!(book.get(&id).unwrap(), &after);
        assert_eq!(
            book.log()
                .iter()
                .filter(|entry| entry.event == NoticeLogEvent::Escalated)
                .count(),
            1
        );

        // C2 holds again: the slots are withdrawn again without reordering.
        book.evaluate_actionability(t(6_000), ControlMode::Erg, true);
        let back = book.get(&id).unwrap();
        assert_eq!(back.actionability, NoticeActionability::Recoverable);
        assert_eq!(back.action_slots(), None);
        assert_eq!(back.state, NoticeState::Escalated, "history kept");
    }

    #[test]
    fn an_actionable_notice_is_raised_with_the_slots_and_skips_escalated() {
        let mut non_recoverable = spec(0);
        non_recoverable.cause = NoticeCause::Fault(Fault::InvalidParameter);
        non_recoverable.recoverable = false;
        let (book, id) = book_with(non_recoverable);
        let notice = book.get(&id).unwrap();
        assert_eq!(notice.state, NoticeState::Raised);
        assert_eq!(notice.actionability, NoticeActionability::Actionable);
        assert_eq!(notice.action_slots(), Some(erg_slots()));
        assert!(
            !book
                .log()
                .iter()
                .any(|entry| entry.event == NoticeLogEvent::Escalated),
            "a notice raised not recoverable skips escalated"
        );
    }

    #[test]
    fn a_standing_notice_reopens_as_a_new_occurrence_with_its_own_eight_seconds() {
        let (mut book, id) = book_with(spec(1_000));
        assert_eq!(book.expire(t(9_000)), 1);
        assert_eq!(
            book.get(&id).unwrap().announcement,
            NoticeAnnouncement::ClearedAutomatically
        );

        // The standing state reopens the announcement: same record, new
        // occurrence, its own 8 s.
        assert!(book.reopen(t(15_000), &id));
        let notice = book.get(&id).unwrap();
        assert_eq!(notice.id, id);
        assert_eq!(notice.raised_at, t(15_000));
        assert_eq!(notice.expires_at, t(23_000));
        assert_eq!(notice.announcement, NoticeAnnouncement::Visible);
        assert_eq!(notice.occurrences, 2);
        assert!(notice.is_standing());
        let NoticeLogEntry { at, event, .. } = book.log().last().unwrap();
        assert_eq!(*at, t(15_000));
        assert_eq!(*event, NoticeLogEvent::Reopened);

        // The new occurrence clears by itself at its own deadline.
        assert_eq!(book.expire(t(23_000)), 1);
        let cleared: Vec<&NoticeLogEntry> = book
            .log()
            .iter()
            .filter(|entry| entry.event == NoticeLogEvent::AnnouncementCleared)
            .collect();
        assert_eq!(cleared.len(), 2);
        assert_eq!(cleared[1].at, t(23_000));
    }

    #[test]
    fn resolution_closes_the_standing_state_and_never_logs_a_late_clear() {
        let (mut book, id) = book_with(spec(1_000));
        // The fault resolves at 3 s, before the deadline.
        assert_eq!(book.resolve_fault(t(3_000), Fault::Deviation), 1);
        let notice = book.get(&id).unwrap();
        assert_eq!(notice.state, NoticeState::Resolved);
        assert!(
            !notice.is_standing(),
            "standing removed when the condition clears"
        );
        assert_eq!(notice.acknowledged_by, Some(NoticeAcknowledgedBy::System));
        assert_eq!(notice.acknowledged_at, Some(t(3_000)));
        let events: Vec<NoticeLogEvent> = book.log().iter().map(|entry| entry.event).collect();
        assert_eq!(
            events,
            vec![
                NoticeLogEvent::Raised,
                NoticeLogEvent::Acknowledged {
                    by: NoticeAcknowledgedBy::System
                },
                NoticeLogEvent::Resolved,
            ]
        );

        // The deadline passes; a resolved notice is not "cleared
        // automatically" any more.
        assert_eq!(book.expire(t(9_000)), 0);
        assert!(
            !book.reopen(t(10_000), &id),
            "a resolved notice cannot reopen"
        );
    }

    #[test]
    fn an_athlete_acknowledgement_keeps_the_notice_open_until_the_condition_clears() {
        let (mut book, id) = book_with(spec(1_000));
        book.evaluate_actionability(t(2_000), ControlMode::Erg, false);
        assert!(book.acknowledge(t(3_000), &id, NoticeAcknowledgedBy::Athlete));
        let notice = book.get(&id).unwrap();
        assert_eq!(notice.state, NoticeState::Acknowledged);
        assert!(notice.is_standing(), "choosing an action does not close it");
        assert_eq!(notice.acknowledged_by, Some(NoticeAcknowledgedBy::Athlete));
        // A second tap does not log a second acknowledgement.
        assert!(!book.acknowledge(t(3_100), &id, NoticeAcknowledgedBy::Athlete));

        assert_eq!(book.resolve_fault(t(5_000), Fault::Deviation), 1);
        let events: Vec<NoticeLogEvent> = book.log().iter().map(|entry| entry.event).collect();
        assert_eq!(
            events,
            vec![
                NoticeLogEvent::Raised,
                NoticeLogEvent::Escalated,
                NoticeLogEvent::Acknowledged {
                    by: NoticeAcknowledgedBy::Athlete
                },
                NoticeLogEvent::Resolved,
            ]
        );
        assert_eq!(book.get(&id).unwrap().state, NoticeState::Resolved);
    }

    #[test]
    fn the_ride_end_removes_every_notice_without_resolving_the_condition() {
        let (mut book, id) = book_with(spec(0));
        book.end_ride();
        assert!(book.notices().is_empty(), "no notice outlives its ride");
        assert!(book.get(&id).is_none());
        assert_eq!(book.expire(t(20_000)), 0, "nothing left to clear");
        assert_eq!(
            book.log()
                .iter()
                .filter(|entry| entry.event == NoticeLogEvent::Resolved)
                .count(),
            0,
            "the open notice stays recorded as unresolved (§9.2 rule 5)"
        );
    }

    #[test]
    fn the_phase_is_warmup_until_the_first_work_segment_begins() {
        let template = WorkoutTemplate::new(
            WorkoutId::new("test-notice-phase").unwrap(),
            "Phase",
            "Phase blocks.",
            false,
            None,
            vec![
                TemplatePart::Segment(Segment {
                    kind: SegmentKind::Warmup,
                    label: "Warm-up".into(),
                    duration_s: 300,
                    target: TargetSpec::Power(crate::workout::Target::PercentFtp(50)),
                    cadence_rpm: None,
                }),
                TemplatePart::Segment(Segment {
                    kind: SegmentKind::Work,
                    label: "Work".into(),
                    duration_s: 600,
                    target: TargetSpec::Power(crate::workout::Target::PercentFtp(90)),
                    cadence_rpm: None,
                }),
            ],
        )
        .unwrap();
        let plan = build_plan(&template, None).unwrap();
        assert_eq!(notice_phase(&plan, 0), NoticePhase::Warmup);
        assert_eq!(notice_phase(&plan, 1), NoticePhase::Work);
        assert_eq!(notice_phase(&plan, 2), NoticePhase::Work);

        // A template with no warm-up is `work` from Start.
        let no_warmup = WorkoutTemplate::new(
            WorkoutId::new("test-notice-no-warmup").unwrap(),
            "No warm-up",
            "Starts in work.",
            false,
            None,
            vec![TemplatePart::Segment(Segment {
                kind: SegmentKind::Work,
                label: "Work".into(),
                duration_s: 600,
                target: TargetSpec::Power(crate::workout::Target::PercentFtp(90)),
                cadence_rpm: None,
            })],
        )
        .unwrap();
        let plan = build_plan(&no_warmup, None).unwrap();
        assert_eq!(notice_phase(&plan, 0), NoticePhase::Work);
    }

    #[test]
    fn a_standing_only_source_notice_never_announces_and_clears_on_the_first_fresh_sample() {
        let mut book = NoticeBook::new();
        let device = DeviceId::new("hrm-dual");
        let id = book.raise(source_spec(4_000, "hrm-dual", vec![Metric::HeartRate]));
        assert_eq!(id, "source-hrm-dual-1");
        let notice = book.get(&id).unwrap();
        assert_eq!(
            notice.announcement,
            NoticeAnnouncement::StandingOnly,
            "no announcement on raise"
        );
        assert_eq!(
            notice.expires_at, notice.raised_at,
            "clearsAtMs == raisedAtMs"
        );
        assert!(!notice.tone, "a standing-only notice never sounds");
        assert_eq!(notice.actionability, NoticeActionability::Recoverable);
        assert_eq!(notice.action_slots(), None, "no Pause/Sim slots");
        assert_eq!(notice.target_w.value(), 0);
        assert!(notice.is_standing(), "standing from the first millisecond");
        assert!(!notice.announcement_visible_at(t(4_001)));

        // No 8 s deadline runs: expire never logs `cleared automatically`.
        assert_eq!(book.expire(t(60_000)), 0);
        assert!(
            !book
                .log()
                .iter()
                .any(|entry| entry.event == NoticeLogEvent::AnnouncementCleared)
        );

        // C2 re-evaluation and attempt refreshes never touch it.
        book.evaluate_actionability(t(5_000), ControlMode::Erg, false);
        book.refresh_attempts(watts(200), 4);
        let notice = book.get(&id).unwrap();
        assert_eq!(notice.actionability, NoticeActionability::Recoverable);
        assert_eq!(notice.state, NoticeState::Raised);
        assert_eq!(notice.attempts, 1);

        // A tap reopens it as a real 8 s occurrence.
        assert!(book.reopen(t(6_000), &id));
        let reopened = book.get(&id).unwrap();
        assert_eq!(reopened.raised_at, t(6_000));
        assert_eq!(reopened.expires_at, t(14_000));
        assert_eq!(reopened.announcement, NoticeAnnouncement::Visible);
        assert_eq!(reopened.occurrences, 2);

        // The first fresh sample resolves it: acknowledged system + resolved.
        assert_eq!(book.resolve_source_stale(t(7_000), &device), 1);
        let resolved = book.get(&id).unwrap();
        assert_eq!(resolved.state, NoticeState::Resolved);
        assert!(!resolved.is_standing());
        assert_eq!(resolved.acknowledged_by, Some(NoticeAcknowledgedBy::System));
        let events: Vec<NoticeLogEvent> = book
            .log()
            .iter()
            .filter(|entry| entry.notice_id == id)
            .map(|entry| entry.event)
            .collect();
        assert_eq!(
            events,
            vec![
                NoticeLogEvent::Raised,
                NoticeLogEvent::Reopened,
                NoticeLogEvent::Acknowledged {
                    by: NoticeAcknowledgedBy::System
                },
                NoticeLogEvent::Resolved,
            ]
        );
        // A second loss raises a fresh record with its own id.
        let second = book.raise(source_spec(9_000, "hrm-dual", vec![Metric::HeartRate]));
        assert_eq!(second, "source-hrm-dual-2");
        assert_ne!(second, id);
        assert_eq!(book.resolve_source_stale(t(10_000), &device), 1);
        assert_eq!(book.open_source_notice(&device), None);
    }

    /// PLT-22, DEV-06, D-APK-12 (7): the suspended-radio statement is one
    /// standing-only notice — no announcement, no cooldown, no action slots —
    /// resolved by the resume (`resolve_stack_suspended`), never escalated and
    /// gone with the ride end.
    #[test]
    fn a_standing_radio_suspended_notice_never_announces_and_resolves_on_the_resume() {
        let mut book = NoticeBook::new();
        let spec = NoticeSpec {
            at: t(3_000),
            cause: NoticeCause::StackSuspended,
            severity: NoticeSeverity::Warning,
            phase: NoticePhase::Work,
            audio_enabled: true,
            recoverable: true,
            mode: ControlMode::Erg,
            announce: false,
            target_w: watts(0),
            measured_w: None,
            attempts: 1,
            block_index: 0,
        };
        let id = book.raise(spec);
        assert_eq!(id, "radio-suspended-1");
        let notice = book.get(&id).unwrap();
        assert_eq!(notice.cause, NoticeCause::StackSuspended);
        assert_eq!(notice.cause.fault(), None, "not an ERG fault");
        assert!(!notice.cause.is_fault());
        assert_eq!(
            notice.announcement,
            NoticeAnnouncement::StandingOnly,
            "standing from the first millisecond, no announcement"
        );
        assert_eq!(
            notice.expires_at, notice.raised_at,
            "clearsAtMs == raisedAtMs — no 8 s deadline"
        );
        assert!(!notice.tone, "a standing-only notice never sounds");
        assert_eq!(notice.actionability, NoticeActionability::Recoverable);
        assert_eq!(notice.action_slots(), None, "no Pause/Sim slots");
        assert!(notice.is_standing());
        assert_eq!(book.open_stack_suspended_notice().unwrap().id, id);

        // No cooldown runs; C2 escalation and attempt refreshes never touch it.
        assert_eq!(book.expire(t(60_000)), 0);
        book.evaluate_actionability(t(4_000), ControlMode::Erg, false);
        book.refresh_attempts(watts(200), 3);
        let notice = book.get(&id).unwrap();
        assert_eq!(notice.actionability, NoticeActionability::Recoverable);
        assert_eq!(notice.state, NoticeState::Raised);
        assert_eq!(notice.attempts, 1);

        // The radio is back: acknowledged system + resolved, the standing
        // state is gone; a second suspension raises a fresh record.
        assert_eq!(book.resolve_stack_suspended(t(5_000)), 1);
        let resolved = book.get(&id).unwrap();
        assert_eq!(resolved.state, NoticeState::Resolved);
        assert!(!resolved.is_standing());
        assert_eq!(resolved.acknowledged_by, Some(NoticeAcknowledgedBy::System));
        assert!(book.open_stack_suspended_notice().is_none());
        assert_eq!(book.resolve_stack_suspended(t(6_000)), 0, "idempotent");
        let second = book.raise(NoticeSpec {
            at: t(7_000),
            cause: NoticeCause::StackSuspended,
            severity: NoticeSeverity::Warning,
            phase: NoticePhase::Work,
            audio_enabled: true,
            recoverable: true,
            mode: ControlMode::Erg,
            announce: false,
            target_w: watts(0),
            measured_w: None,
            attempts: 1,
            block_index: 0,
        });
        assert_eq!(second, "radio-suspended-2");
        assert_ne!(second, id);

        // The ride end removes it without resolving the condition (§9.2 rule 5).
        book.end_ride();
        assert!(book.notices().is_empty());
        assert!(book.open_stack_suspended_notice().is_none());
    }

    #[test]
    fn an_erg_fault_notice_and_a_source_notice_stand_beside_each_other() {
        let mut book = NoticeBook::new();
        let fault_id = book.raise(spec(1_000));
        let source_id = book.raise(source_spec(2_000, "hrm-dual", vec![Metric::HeartRate]));

        // Both are open at once and found by their own lookups.
        assert_eq!(book.open_notices().len(), 2);
        assert_eq!(book.open_fault_notice().unwrap().id, fault_id);
        assert_eq!(
            book.open_source_notice(&DeviceId::new("hrm-dual"))
                .unwrap()
                .id,
            source_id
        );
        assert_eq!(book.open_notice_by_id(&source_id).unwrap().id, source_id);

        // C2 escalation touches only the ERG fault notice.
        book.evaluate_actionability(t(3_000), ControlMode::Erg, false);
        assert_eq!(
            book.get(&fault_id).unwrap().actionability,
            NoticeActionability::Actionable
        );
        assert_eq!(
            book.get(&source_id).unwrap().actionability,
            NoticeActionability::Recoverable
        );
        assert_eq!(book.get(&source_id).unwrap().state, NoticeState::Raised);

        // The attempt refresh only touches the fault notice.
        book.refresh_attempts(watts(200), 3);
        assert_eq!(book.get(&fault_id).unwrap().attempts, 3);
        assert_eq!(book.get(&source_id).unwrap().attempts, 1);

        // Resolving the fault leaves the source notice standing, and back.
        assert_eq!(book.resolve_fault(t(4_000), Fault::Deviation), 1);
        assert_eq!(book.open_notices().len(), 1);
        assert!(book.get(&source_id).unwrap().is_open());
        assert_eq!(
            book.resolve_source_stale(t(5_000), &DeviceId::new("hrm-dual")),
            1
        );
        assert!(book.open_notices().is_empty());
    }

    #[test]
    fn every_word_is_the_stable_wire_vocabulary() {
        assert_eq!(NoticeSeverity::default(), NoticeSeverity::Warning);
        assert_eq!(NoticeSeverity::Info.word(), "info");
        assert_eq!(NoticeSeverity::Success.word(), "success");
        assert_eq!(NoticeSeverity::Warning.word(), "warning");
        assert_eq!(NoticeSeverity::Danger.word(), "danger");
        assert_eq!(NoticePhase::Warmup.word(), "warmup");
        assert_eq!(NoticePhase::Work.word(), "work");
        assert_eq!(NoticeActionability::Recoverable.word(), "recoverable");
        assert_eq!(NoticeActionability::Actionable.word(), "actionable");
        assert_eq!(NoticeAction::Pause.word(), "pause");
        assert_eq!(NoticeAction::Sim.word(), "sim");
        assert_eq!(NoticeState::Raised.word(), "raised");
        assert_eq!(NoticeState::Escalated.word(), "escalated");
        assert_eq!(NoticeState::Acknowledged.word(), "acknowledged");
        assert_eq!(NoticeState::Resolved.word(), "resolved");
        assert_eq!(NoticeAcknowledgedBy::Athlete.word(), "athlete");
        assert_eq!(NoticeAcknowledgedBy::System.word(), "system");
        assert_eq!(NoticeAnnouncement::Visible.word(), "visible");
        assert_eq!(
            NoticeAnnouncement::ClearedAutomatically.word(),
            "cleared automatically"
        );
        assert_eq!(NoticeAnnouncement::StandingOnly.word(), "standing only");
        assert_eq!(NoticeLogEvent::Raised.word(), "raised");
        assert_eq!(NoticeLogEvent::Reopened.word(), "reopened");
        assert_eq!(NoticeLogEvent::Escalated.word(), "escalated");
        assert_eq!(
            NoticeLogEvent::Acknowledged {
                by: NoticeAcknowledgedBy::Athlete
            }
            .word(),
            "acknowledged athlete"
        );
        assert_eq!(
            NoticeLogEvent::Acknowledged {
                by: NoticeAcknowledgedBy::System
            }
            .word(),
            "acknowledged system"
        );
        assert_eq!(NoticeLogEvent::Resolved.word(), "resolved");
        assert_eq!(
            NoticeLogEvent::AnnouncementCleared.word(),
            "cleared automatically"
        );
        // NTC-04: the two fixed slots are Pause then Sim, in that order, always.
        assert_eq!(NOTICE_PRIMARY_ACTION, NoticeAction::Pause);
        assert_eq!(NOTICE_SECONDARY_ACTION, NoticeAction::Sim);
        assert_eq!(NOTICE_PRIMARY_ACTION.word(), "pause");
        assert_eq!(NOTICE_SECONDARY_ACTION.word(), "sim");
    }

    #[test]
    fn a_fault_cause_carries_its_fault_and_the_other_causes_carry_none() {
        let fault = NoticeCause::Fault(Fault::LinkLost);
        assert!(fault.is_fault());
        assert_eq!(fault.fault(), Some(Fault::LinkLost));
        let source = NoticeCause::SourceStale(NoticeSource::new(
            DeviceId::new("hrm-dual"),
            "Garmin HRM-Dual",
            vec![Metric::HeartRate],
        ));
        assert!(!source.is_fault());
        assert_eq!(source.fault(), None);
        assert!(!NoticeCause::StackSuspended.is_fault());
        assert_eq!(NoticeCause::StackSuspended.fault(), None);

        // The cause names the notice id: fault code, source device, radio.
        let mut book = NoticeBook::new();
        let mut link_lost = spec(0);
        link_lost.cause = NoticeCause::Fault(Fault::LinkLost);
        assert_eq!(book.raise(link_lost), "erg-link_lost-1");
        assert_eq!(
            book.raise(source_spec(1_000, "hrm-dual", vec![Metric::HeartRate])),
            "source-hrm-dual-2"
        );
    }

    #[test]
    fn open_notice_answers_the_first_open_record_and_none_once_everything_resolved() {
        let mut book = NoticeBook::new();
        assert!(
            book.open_notice().is_none(),
            "an empty book has no open notice"
        );
        let fault_id = book.raise(spec(1_000));
        let source_id = book.raise(source_spec(2_000, "hrm-dual", vec![Metric::HeartRate]));
        assert_eq!(book.open_notice().unwrap().id, fault_id);
        assert_eq!(book.resolve_fault(t(3_000), Fault::Deviation), 1);
        assert_eq!(
            book.open_notice().unwrap().id,
            source_id,
            "the standing source notice is the next open one"
        );
        assert_eq!(
            book.resolve_source_stale(t(4_000), &DeviceId::new("hrm-dual")),
            1
        );
        assert!(book.open_notice().is_none());
        assert!(
            book.get(&fault_id).is_some(),
            "a resolved record stays in the list"
        );
        assert!(book.open_notices().is_empty());
    }

    #[test]
    fn an_unknown_or_already_resolved_notice_is_never_acknowledged_reopened_or_resolved() {
        let mut book = NoticeBook::new();
        // Unknown id: every call refuses and nothing is logged.
        assert!(!book.acknowledge(t(1_000), "no-such-notice", NoticeAcknowledgedBy::Athlete));
        assert!(!book.reopen(t(1_000), "no-such-notice"));
        assert!(!book.resolve_by_system(t(1_000), "no-such-notice"));
        assert_eq!(book.resolve_fault(t(1_000), Fault::Deviation), 0);
        assert_eq!(
            book.resolve_source_stale(t(1_000), &DeviceId::new("hrm-dual")),
            0
        );
        assert_eq!(book.resolve_stack_suspended(t(1_000)), 0);
        assert!(book.log().is_empty());

        // Once resolved the record is closed for every call.
        let (mut book, id) = book_with(spec(1_000));
        assert_eq!(book.resolve_fault(t(2_000), Fault::Deviation), 1);
        assert!(!book.acknowledge(t(3_000), &id, NoticeAcknowledgedBy::Athlete));
        assert!(!book.reopen(t(3_000), &id));
        assert!(!book.resolve_by_system(t(4_000), &id));
        assert_eq!(book.resolve_fault(t(5_000), Fault::Deviation), 0);
        let events: Vec<NoticeLogEvent> = book.log().iter().map(|entry| entry.event).collect();
        assert_eq!(
            events,
            vec![
                NoticeLogEvent::Raised,
                NoticeLogEvent::Acknowledged {
                    by: NoticeAcknowledgedBy::System
                },
                NoticeLogEvent::Resolved,
            ],
            "no late acknowledgement, reopen or second resolution"
        );
        assert_eq!(book.get(&id).unwrap().occurrences, 1);
    }

    #[test]
    fn resolving_another_fault_leaves_the_open_fault_notice_alone() {
        let (mut book, id) = book_with(spec(1_000));
        assert_eq!(
            book.resolve_fault(t(2_000), Fault::LinkLost),
            0,
            "a cleared fault closes only the notice raised for that fault"
        );
        assert!(book.get(&id).unwrap().is_open());
        assert_eq!(book.resolve_fault(t(3_000), Fault::Deviation), 1);
        assert_eq!(book.get(&id).unwrap().state, NoticeState::Resolved);
    }

    #[test]
    fn the_same_cause_after_a_resolution_raises_a_new_notice_and_the_old_one_stays_closed() {
        let mut book = NoticeBook::new();
        let first = book.raise(spec(1_000));
        assert_eq!(first, "erg-deviation-1");
        assert_eq!(book.resolve_fault(t(2_000), Fault::Deviation), 1);

        // The same cause again is a new record with its own id — the closed
        // one is never revived, not even by a reopen tap.
        let second = book.raise(spec(5_000));
        assert_eq!(second, "erg-deviation-2");
        assert_ne!(second, first);
        let old = book.get(&first).unwrap();
        assert_eq!(old.state, NoticeState::Resolved);
        assert_eq!(old.occurrences, 1);
        assert!(!old.is_open());
        assert!(
            !book.reopen(t(6_000), &first),
            "a closed notice is not revived"
        );
        let old = book.get(&first).unwrap();
        assert_eq!(old.state, NoticeState::Resolved);
        assert_eq!(old.occurrences, 1);
        assert_eq!(book.open_fault_notice().unwrap().id, second);
        assert_eq!(book.open_notices().len(), 1, "only the new record stands");

        // Closing the new one leaves the old one closed and the log keeps the
        // two records apart.
        assert_eq!(book.resolve_fault(t(7_000), Fault::Deviation), 1);
        assert!(book.open_fault_notice().is_none());
        assert_eq!(book.get(&first).unwrap().state, NoticeState::Resolved);
        assert_eq!(book.get(&second).unwrap().state, NoticeState::Resolved);
        let resolved: Vec<&str> = book
            .log()
            .iter()
            .filter(|entry| entry.event == NoticeLogEvent::Resolved)
            .map(|entry| entry.notice_id.as_str())
            .collect();
        assert_eq!(resolved, vec![first.as_str(), second.as_str()]);
    }

    #[test]
    fn evaluate_actionability_leaves_resolved_notices_alone_and_escalates_only_from_raised() {
        // A resolved notice: neither direction of C2 touches it or logs.
        let mut non_recoverable = spec(1_000);
        non_recoverable.cause = NoticeCause::Fault(Fault::InvalidParameter);
        non_recoverable.recoverable = false;
        let (mut book, id) = book_with(non_recoverable);
        assert_eq!(book.resolve_fault(t(2_000), Fault::InvalidParameter), 1);
        let log_len = book.log().len();
        book.evaluate_actionability(t(3_000), ControlMode::Erg, false);
        book.evaluate_actionability(t(4_000), ControlMode::Erg, true);
        let notice = book.get(&id).unwrap();
        assert_eq!(notice.actionability, NoticeActionability::Actionable);
        assert_eq!(notice.action_slots(), Some(erg_slots()));
        assert_eq!(notice.state, NoticeState::Resolved);
        assert_eq!(notice.escalated_at, None);
        assert_eq!(book.log().len(), log_len, "a closed notice logs nothing");

        // A recoverable notice whose fault stays recoverable is left exactly as
        // it was raised: no slots, no transition, no log row.
        let (mut book, id) = book_with(spec(1_000));
        let before = book.get(&id).unwrap().clone();
        book.evaluate_actionability(t(2_000), ControlMode::Erg, true);
        assert_eq!(book.get(&id).unwrap(), &before);
        assert_eq!(book.get(&id).unwrap().state, NoticeState::Raised);
        assert_eq!(book.log().len(), 1, "only the raise row");

        // Withdrawing the slots again keeps `escalated` as history and logs no
        // second transition.
        let (mut book, id) = book_with(spec(1_000));
        book.evaluate_actionability(t(2_000), ControlMode::Erg, false);
        book.evaluate_actionability(t(3_000), ControlMode::Erg, true);
        assert_eq!(
            book.get(&id).unwrap().actionability,
            NoticeActionability::Recoverable
        );
        assert_eq!(book.get(&id).unwrap().state, NoticeState::Escalated);
        assert_eq!(
            book.log()
                .iter()
                .filter(|entry| entry.event == NoticeLogEvent::Escalated)
                .count(),
            1
        );

        // An acknowledged notice gets the slots but keeps its state: the
        // escalation transition belongs to `raised` alone.
        let (mut book, id) = book_with(spec(1_000));
        assert!(book.acknowledge(t(2_000), &id, NoticeAcknowledgedBy::Athlete));
        book.evaluate_actionability(t(3_000), ControlMode::Erg, false);
        let notice = book.get(&id).unwrap();
        assert_eq!(notice.actionability, NoticeActionability::Actionable);
        assert_eq!(notice.action_slots(), Some(erg_slots()));
        assert_eq!(notice.state, NoticeState::Acknowledged);
        assert_eq!(notice.escalated_at, None);
        assert!(
            !book
                .log()
                .iter()
                .any(|entry| entry.event == NoticeLogEvent::Escalated)
        );
    }

    #[test]
    fn notice_phase_without_a_work_block_follows_the_active_block_kind() {
        let template = WorkoutTemplate::new(
            WorkoutId::new("test-notice-phase-no-work").unwrap(),
            "Only warm-up",
            "A template that never reaches work.",
            false,
            None,
            vec![TemplatePart::Segment(Segment {
                kind: SegmentKind::Warmup,
                label: "Warm-up".into(),
                duration_s: 300,
                target: TargetSpec::Power(crate::workout::Target::PercentFtp(50)),
                cadence_rpm: None,
            })],
        )
        .unwrap();
        let plan = build_plan(&template, None).unwrap();
        assert_eq!(plan.blocks[0].kind, SegmentKind::Warmup);
        assert_eq!(
            notice_phase(&plan, 0),
            NoticePhase::Warmup,
            "no work block in the plan: the active warm-up block stays warm-up"
        );
        assert_eq!(
            notice_phase(&plan, 7),
            NoticePhase::Work,
            "no plan block at that index: the fallback is work"
        );
    }

    /// NTC-04, NFR-30, §9.7 — "a notice offers only actions that do something
    /// in the current control mode": ERG actionable → the fixed slots
    /// `[pause, sim]`; SIM actionable → only `[pause]` (Sim there would be the
    /// no-op); recoverable → no action group in either mode.
    #[test]
    fn ntc_04_notice_action_slots_depend_on_the_control_mode() {
        assert!(NoticeAction::Pause.available_in(ControlMode::Erg));
        assert!(NoticeAction::Pause.available_in(ControlMode::Sim));
        assert!(NoticeAction::Sim.available_in(ControlMode::Erg));
        assert!(
            !NoticeAction::Sim.available_in(ControlMode::Sim),
            "Sim is the no-op while the ride is already in SIM"
        );

        // ERG actionable: Pause then Sim, two slots, in that order.
        let erg = notice_action_slots(ControlMode::Erg, false).unwrap();
        assert_eq!(erg, erg_slots());
        assert_eq!(
            erg.iter().collect::<Vec<_>>(),
            vec![NoticeAction::Pause, NoticeAction::Sim]
        );
        assert_eq!(erg.count(), 2);
        assert!(erg.contains(NoticeAction::Pause));
        assert!(erg.contains(NoticeAction::Sim));
        assert_eq!(notice_action_slots(ControlMode::Erg, true), None);

        // SIM actionable: Pause alone, never a Sim slot.
        let sim = notice_action_slots(ControlMode::Sim, false).unwrap();
        assert_eq!(sim, sim_slots());
        assert_eq!(sim.iter().collect::<Vec<_>>(), vec![NoticeAction::Pause]);
        assert_eq!(sim.count(), 1);
        assert!(sim.contains(NoticeAction::Pause));
        assert!(
            !sim.contains(NoticeAction::Sim),
            "not offered in SIM: the slot would be a no-op"
        );
        assert_eq!(notice_action_slots(ControlMode::Sim, true), None);

        // A notice raised actionable carries the slots of its mode.
        let mut erg_spec = spec(0);
        erg_spec.recoverable = false;
        let (book, id) = book_with(erg_spec);
        assert_eq!(book.get(&id).unwrap().action_slots(), Some(erg_slots()));

        let mut sim_spec = spec(0);
        sim_spec.recoverable = false;
        sim_spec.mode = ControlMode::Sim;
        let (book, id) = book_with(sim_spec);
        let raised = book.get(&id).unwrap();
        assert_eq!(raised.actionability, NoticeActionability::Actionable);
        assert_eq!(raised.action_slots(), Some(sim_slots()));
        assert_eq!(raised.primary_action, Some(NoticeAction::Pause));
        assert_eq!(raised.secondary_action, None, "no Sim slot in SIM");
    }

    /// NTC-04, NFR-30, §9.7 — a recoverable notice that escalates in SIM
    /// reveals Pause only, and the slots follow the control mode: SIM → ERG
    /// adds the second slot again, ERG → SIM withdraws it — same record, same
    /// order, no re-raise and no second escalation entry.
    #[test]
    fn ntc_04_escalation_in_sim_offers_pause_only_and_a_mode_change_moves_the_slots() {
        let mut sim_spec = spec(1_000);
        sim_spec.mode = ControlMode::Sim;
        let (mut book, id) = book_with(sim_spec);
        assert_eq!(book.get(&id).unwrap().action_slots(), None);

        // C2 turns false while in SIM: escalated in place with the Pause slot.
        book.evaluate_actionability(t(4_000), ControlMode::Sim, false);
        let escalated = book.get(&id).unwrap().clone();
        assert_eq!(escalated.state, NoticeState::Escalated);
        assert_eq!(escalated.escalated_at, Some(t(4_000)));
        assert_eq!(escalated.actionability, NoticeActionability::Actionable);
        assert_eq!(escalated.action_slots(), Some(sim_slots()));
        assert_eq!(escalated.primary_action, Some(NoticeAction::Pause));
        assert_eq!(escalated.secondary_action, None);

        // SIM → ERG: the second slot is added, nothing else moves.
        book.evaluate_actionability(t(5_000), ControlMode::Erg, false);
        let erg = book.get(&id).unwrap().clone();
        assert_eq!(erg.id, id, "same notice");
        assert_eq!(erg.raised_at, t(1_000), "not re-raised");
        assert_eq!(erg.expires_at, t(9_000), "the deadline is not moved");
        assert_eq!(erg.action_slots(), Some(erg_slots()));
        assert_eq!(erg.primary_action, Some(NoticeAction::Pause));
        assert_eq!(erg.secondary_action, Some(NoticeAction::Sim));
        assert_eq!(erg.state, NoticeState::Escalated, "not escalated twice");
        assert_eq!(erg.escalated_at, Some(t(4_000)));

        // ERG → SIM: Sim is withdrawn again; Pause stays the primary slot.
        book.evaluate_actionability(t(6_000), ControlMode::Sim, false);
        let back = book.get(&id).unwrap();
        assert_eq!(back.action_slots(), Some(sim_slots()));
        assert_eq!(back.primary_action, Some(NoticeAction::Pause));
        assert_eq!(back.secondary_action, None);
        assert_eq!(back.state, NoticeState::Escalated);
        assert_eq!(
            book.log()
                .iter()
                .filter(|entry| entry.event == NoticeLogEvent::Escalated)
                .count(),
            1,
            "the mode change never logs a second escalation"
        );
    }
}
