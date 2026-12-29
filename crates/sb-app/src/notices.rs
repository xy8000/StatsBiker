//! The notice read view: the domain record of `sb-domain::notice` plus the
//! English copy the UI renders (NTC-01, NTC-04, NFR-57).
//!
//! All notice copy of the core lives here, in one place: the title of the
//! cause and the one body sentence the §9.5 text rules ask for — cause, target
//! and measured power, the attempt count, and the actions the notice actually
//! offers, in their fixed order, only while the notice is actionable
//! (`Choose Pause or Sim.` in ERG, `Choose Pause.` in SIM — NTC-04, NFR-30).
//! A recoverable notice says what is true and that the system is still
//! retrying; it names no action, because it offers none.
//!
//! A standing-only source notice (a sensor that stopped sending, NTC-01) has
//! its own pair of sentences: the title names the metric the source stopped
//! delivering and the body names the device it came from — the age stays in
//! the LIVE-06 stale label, never in the frozen notice text.

use sb_domain::{Fault, Metric, Notice, NoticeAction, NoticeActionSlots, NoticeCause};

/// One notice as the live read model carries it to the UI contract: the
/// domain record (lifecycle, actionability, timestamps) and the copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeView {
    pub notice: Notice,
    pub title: String,
    pub body: String,
}

impl NoticeView {
    pub fn from_notice(notice: &Notice) -> Self {
        Self {
            title: notice_title(&notice.cause).to_owned(),
            body: notice_body(notice),
            notice: notice.clone(),
        }
    }
}

/// The cause title of a notice (§9.5: the notice is two lines at default text
/// size — a title and one sentence).
pub fn notice_title(cause: &NoticeCause) -> &'static str {
    match cause {
        NoticeCause::Fault(cause) => match cause {
            Fault::Deviation | Fault::NoResponse => "Trainer is not following the target",
            Fault::WriteTimeout => "Trainer did not answer the target",
            Fault::OperationFailed => "Trainer refused the target write",
            Fault::LinkLost => "Trainer connection lost",
            Fault::Unsupported => "Target not supported by the trainer",
            Fault::InvalidParameter => "Target rejected by the trainer",
            Fault::NotPermitted => "Trainer control not permitted",
            Fault::DeviceFault => "Trainer reported a fault",
        },
        NoticeCause::SourceStale(source) => match sole_metric(&source.metrics) {
            Some(Metric::HeartRate) => "Heart rate sensor not sending",
            Some(Metric::Power) => "Power sensor not sending",
            Some(Metric::Cadence) => "Cadence sensor not sending",
            _ => "Sensor not sending",
        },
        // PLT-22, DEV-06, PLT-19: the `DSN-02 · Locked — ride continues` row.
        NoticeCause::StackSuspended => "Radio suspended",
    }
}

/// The one metric a source notice is about, or `None` when the device stopped
/// supplying more than one displayed metric (`Sensor not sending`).
fn sole_metric(metrics: &[Metric]) -> Option<Metric> {
    match metrics {
        [metric] => Some(*metric),
        _ => None,
    }
}

/// The one-sentence cause of a notice (§9.3 fault code).
fn cause_sentence(cause: Fault) -> &'static str {
    match cause {
        Fault::Deviation => {
            "The trainer accepted the target but measured power is outside the band."
        }
        Fault::NoResponse => "The trainer accepted the target but measured power did not follow.",
        Fault::WriteTimeout => "The trainer did not answer the target write in time.",
        Fault::OperationFailed => "The trainer reported the target write as failed.",
        Fault::LinkLost => "The trainer connection dropped.",
        Fault::Unsupported => "The trainer reported the target as unsupported.",
        Fault::InvalidParameter => "The trainer rejected the target as invalid.",
        Fault::NotPermitted => "The trainer refused target control.",
        Fault::DeviceFault => "The trainer reported a device fault.",
    }
}

/// The body sentence of §9.5's text rules: cause, target and measured power,
/// attempt count, and — only while actionable — the actions the notice offers
/// in the control mode, in their fixed Pause then Sim order (NTC-04: in SIM
/// the notice carries Pause only, so the sentence names no Sim). A source
/// notice names what is missing and from which device, followed by the same
/// recoverable closing sentence.
pub fn notice_body(notice: &Notice) -> String {
    match &notice.cause {
        NoticeCause::SourceStale(source) => {
            let missing = match sole_metric(&source.metrics) {
                Some(Metric::HeartRate) => "No heart-rate data from",
                Some(Metric::Power) => "No power data from",
                Some(Metric::Cadence) => "No cadence data from",
                _ => "No sensor data from",
            };
            let name = if source.name.trim().is_empty() {
                source.device.as_str()
            } else {
                source.name.as_str()
            };
            format!("{missing} {name}. The system is still retrying.")
        }
        // PLT-22, DEV-06, PLT-19: one body sentence in the `DSN-02 · Locked`
        // wording — uploads paused, nothing dropped, nothing invented. The
        // stale values stay stale in the LIVE-06 labels; no age is printed
        // into the frozen notice text.
        NoticeCause::StackSuspended => {
            "Uploads are paused while the radio is off — nothing is dropped and no samples were invented."
                .to_owned()
        }
        NoticeCause::Fault(fault) => {
            let measured = match notice.measured_w {
                Some(w) => format!("{} W", w.value()),
                None => "no reading".to_owned(),
            };
            let tail = match notice.action_slots() {
                Some(slots) => slot_sentence(slots),
                None => "The system is still retrying.".to_owned(),
            };
            format!(
                "{} Target {} W · measured {measured} · attempt {}. {tail}",
                cause_sentence(*fault),
                notice.target_w.value(),
                notice.attempts
            )
        }
    }
}

/// The closing sentence of an actionable notice (§9.5 text rules, NTC-04):
/// the slots the notice actually carries — `Choose Pause or Sim.` with two,
/// `Choose Pause.` with one (SIM).
fn slot_sentence(slots: NoticeActionSlots) -> String {
    match (slots.primary, slots.secondary) {
        (primary, Some(secondary)) => {
            format!("Choose {} or {}.", primary.label(), secondary.label())
        }
        (primary, None) => format!("Choose {}.", primary.label()),
    }
}

trait ActionLabel {
    fn label(self) -> &'static str;
}

impl ActionLabel for NoticeAction {
    fn label(self) -> &'static str {
        match self {
            NoticeAction::Pause => "Pause",
            NoticeAction::Sim => "Sim",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_domain::{
        ControlMode, DeviceId, Millis, NoticePhase, NoticeSeverity, NoticeSource, NoticeSpec,
        NoticeState, Watt,
    };

    fn notice(recoverable: bool) -> Notice {
        notice_in(ControlMode::Erg, recoverable)
    }

    fn notice_in(mode: ControlMode, recoverable: bool) -> Notice {
        let spec = NoticeSpec {
            at: Millis::from_millis(1_000),
            cause: NoticeCause::Fault(Fault::NoResponse),
            severity: NoticeSeverity::Warning,
            phase: NoticePhase::Work,
            audio_enabled: true,
            recoverable,
            mode,
            announce: true,
            target_w: Watt::new(200).unwrap(),
            measured_w: Some(Watt::new(150).unwrap()),
            attempts: 2,
            block_index: 1,
        };
        let mut book = sb_domain::NoticeBook::new();
        let id = book.raise(spec);
        book.get(&id).unwrap().clone()
    }

    fn source_notice(metrics: Vec<Metric>) -> Notice {
        let spec = NoticeSpec {
            at: Millis::from_millis(1_000),
            cause: NoticeCause::SourceStale(NoticeSource::new(
                DeviceId::new("hrm-dual"),
                "Garmin HRM-Dual",
                metrics,
            )),
            severity: NoticeSeverity::Warning,
            phase: NoticePhase::Work,
            audio_enabled: true,
            recoverable: true,
            mode: ControlMode::Erg,
            announce: false,
            target_w: Watt::saturating(0),
            measured_w: None,
            attempts: 1,
            block_index: 1,
        };
        let mut book = sb_domain::NoticeBook::new();
        let id = book.raise(spec);
        book.get(&id).unwrap().clone()
    }

    #[test]
    fn the_body_states_cause_numbers_and_attempts() {
        let view = NoticeView::from_notice(&notice(true));
        assert_eq!(view.title, "Trainer is not following the target");
        assert!(view.body.contains("target"), "cause sentence present");
        assert!(view.body.contains("Target 200 W"));
        assert!(view.body.contains("measured 150 W"));
        assert!(view.body.contains("attempt 2"));
    }

    #[test]
    fn a_recoverable_notice_names_no_action_and_an_actionable_one_names_both_in_order() {
        let recoverable = NoticeView::from_notice(&notice(true));
        assert!(recoverable.body.ends_with("The system is still retrying."));
        assert!(!recoverable.body.contains("Pause"));
        assert!(!recoverable.body.contains("Sim"));

        let actionable = NoticeView::from_notice(&notice(false));
        assert!(actionable.body.contains("Choose Pause or Sim."));
        assert!(
            actionable.body.find("Pause") < actionable.body.find("Sim"),
            "Pause before Sim (NTC-04)"
        );
        assert_eq!(actionable.notice.state, NoticeState::Raised);
    }

    /// NTC-04, NFR-30, §9.5 — the body names the actions the notice offers and
    /// no others: `Choose Pause or Sim.` in ERG, `Choose Pause.` in SIM (Sim
    /// there would be the no-op); a recoverable notice in SIM names no action
    /// either.
    #[test]
    fn ntc_04_the_body_names_the_actions_the_control_mode_offers() {
        let erg = NoticeView::from_notice(&notice_in(ControlMode::Erg, false));
        assert!(
            erg.body.ends_with("Choose Pause or Sim."),
            "ERG: {}",
            erg.body
        );
        assert!(erg.body.find("Pause") < erg.body.find("Sim"));

        let sim = NoticeView::from_notice(&notice_in(ControlMode::Sim, false));
        assert!(sim.body.ends_with("Choose Pause."), "SIM: {}", sim.body);
        assert!(
            !sim.body.contains("Sim"),
            "SIM offers no Sim slot, so the body names none: {}",
            sim.body
        );
        assert!(
            !sim.body.contains(" or "),
            "one action, no choice to state: {}",
            sim.body
        );
        assert_eq!(
            sim.notice.action_slots(),
            Some(NoticeActionSlots {
                primary: NoticeAction::Pause,
                secondary: None
            })
        );
        assert_eq!(sim.notice.actionability.word(), "actionable");

        let recoverable = NoticeView::from_notice(&notice_in(ControlMode::Sim, true));
        assert!(recoverable.body.ends_with("The system is still retrying."));
        assert!(!recoverable.body.contains("Pause") && !recoverable.body.contains("Sim"));
    }

    #[test]
    fn a_missing_reading_is_named_not_printed_as_zero() {
        let spec = NoticeSpec {
            at: Millis::ZERO,
            cause: NoticeCause::Fault(Fault::LinkLost),
            severity: NoticeSeverity::Warning,
            phase: NoticePhase::Work,
            audio_enabled: true,
            recoverable: false,
            mode: ControlMode::Erg,
            announce: true,
            target_w: Watt::new(200).unwrap(),
            measured_w: None,
            attempts: 1,
            block_index: 0,
        };
        let mut book = sb_domain::NoticeBook::new();
        let id = book.raise(spec);
        let view = NoticeView::from_notice(book.get(&id).unwrap());
        assert!(view.body.contains("measured no reading"));
    }

    #[test]
    fn the_suspended_radio_notice_states_the_dsn_wording_in_one_sentence() {
        let spec = NoticeSpec {
            at: Millis::from_millis(3_000),
            cause: NoticeCause::StackSuspended,
            severity: NoticeSeverity::Warning,
            phase: NoticePhase::Work,
            audio_enabled: true,
            recoverable: true,
            mode: ControlMode::Erg,
            announce: false,
            target_w: Watt::saturating(0),
            measured_w: None,
            attempts: 1,
            block_index: 0,
        };
        let mut book = sb_domain::NoticeBook::new();
        let id = book.raise(spec);
        let view = NoticeView::from_notice(book.get(&id).unwrap());
        assert_eq!(view.title, "Radio suspended");
        assert_eq!(
            view.body,
            "Uploads are paused while the radio is off — nothing is dropped and no samples were invented."
        );
        assert!(
            !view.body.contains("Pause") && !view.body.contains("Sim"),
            "NTC-04: a recoverable notice names no action"
        );
        assert!(view.notice.is_standing(), "the standing row stays");
        assert_eq!(
            view.notice.action_slots(),
            None,
            "no action group at all while recoverable (NTC-04)"
        );
    }

    #[test]
    fn a_source_notice_names_the_metric_and_the_device() {
        let heart_rate = NoticeView::from_notice(&source_notice(vec![Metric::HeartRate]));
        assert_eq!(heart_rate.title, "Heart rate sensor not sending");
        assert_eq!(
            heart_rate.body,
            "No heart-rate data from Garmin HRM-Dual. The system is still retrying."
        );
        assert!(!heart_rate.body.contains("Pause"));
        assert!(!heart_rate.body.contains("Sim"));

        let power = NoticeView::from_notice(&source_notice(vec![Metric::Power]));
        assert_eq!(power.title, "Power sensor not sending");
        assert_eq!(
            power.body,
            "No power data from Garmin HRM-Dual. The system is still retrying."
        );

        let cadence = NoticeView::from_notice(&source_notice(vec![Metric::Cadence]));
        assert_eq!(cadence.title, "Cadence sensor not sending");
        assert_eq!(
            cadence.body,
            "No cadence data from Garmin HRM-Dual. The system is still retrying."
        );

        // A device that stopped delivering two displayed metrics gets the
        // generic pair, not two notices.
        let both = NoticeView::from_notice(&source_notice(vec![Metric::Power, Metric::HeartRate]));
        assert_eq!(both.title, "Sensor not sending");
        assert_eq!(
            both.body,
            "No sensor data from Garmin HRM-Dual. The system is still retrying."
        );
    }
}
