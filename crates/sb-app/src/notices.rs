//! The notice read view: the domain record of `sb-domain::notice` plus the
//! English copy the UI renders (NTC-01, NTC-04, NFR-57).
//!
//! All notice copy of the core lives here, in one place: the title of the
//! cause and the one body sentence the §9.5 text rules ask for — cause, target
//! and measured power, the attempt count, and the two actions in their fixed
//! order only while the notice is actionable. A recoverable notice says what
//! is true and that the system is still retrying; it names no action, because
//! it offers none.

use sb_domain::{Fault, Notice, NoticeAction, NoticeActionability};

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
            title: notice_title(notice.cause).to_owned(),
            body: notice_body(notice),
            notice: notice.clone(),
        }
    }
}

/// The cause title of a notice (§9.5: the notice is two lines at default text
/// size — a title and one sentence).
pub fn notice_title(cause: Fault) -> &'static str {
    match cause {
        Fault::Deviation | Fault::NoResponse => "Trainer is not following the target",
        Fault::WriteTimeout => "Trainer did not answer the target",
        Fault::OperationFailed => "Trainer refused the target write",
        Fault::LinkLost => "Trainer connection lost",
        Fault::Unsupported => "Target not supported by the trainer",
        Fault::InvalidParameter => "Target rejected by the trainer",
        Fault::NotPermitted => "Trainer control not permitted",
        Fault::DeviceFault => "Trainer reported a fault",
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
/// attempt count, and — only while actionable — the two actions in their fixed
/// Pause then Sim order.
pub fn notice_body(notice: &Notice) -> String {
    let measured = match notice.measured_w {
        Some(w) => format!("{} W", w.value()),
        None => "no reading".to_owned(),
    };
    let tail = match notice.actionability {
        NoticeActionability::Recoverable => "The system is still retrying.".to_owned(),
        NoticeActionability::Actionable => {
            let slots = notice
                .action_slots()
                .unwrap_or([NoticeAction::Pause, NoticeAction::Sim]);
            format!("Choose {} or {}.", slots[0].label(), slots[1].label())
        }
    };
    format!(
        "{} Target {} W · measured {measured} · attempt {}. {tail}",
        cause_sentence(notice.cause),
        notice.target_w.value(),
        notice.attempts
    )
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
    use sb_domain::{Millis, NoticePhase, NoticeSeverity, NoticeSpec, NoticeState, Watt};

    fn notice(recoverable: bool) -> Notice {
        let spec = NoticeSpec {
            at: Millis::from_millis(1_000),
            cause: Fault::NoResponse,
            severity: NoticeSeverity::Warning,
            phase: NoticePhase::Work,
            audio_enabled: true,
            recoverable,
            target_w: Watt::new(200).unwrap(),
            measured_w: Some(Watt::new(150).unwrap()),
            attempts: 2,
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

    #[test]
    fn a_missing_reading_is_named_not_printed_as_zero() {
        let spec = NoticeSpec {
            at: Millis::ZERO,
            cause: Fault::LinkLost,
            severity: NoticeSeverity::Warning,
            phase: NoticePhase::Work,
            audio_enabled: true,
            recoverable: false,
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
}
