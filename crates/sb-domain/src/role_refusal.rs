//! The named role-refusal vocabulary (DEV-04, #554).
//!
//! A role assignment is refused for one of four reasons an athlete can tell
//! apart and act on: another device holds the control role, the control
//! trainer keeps it while it is connected, the device does not measure the
//! metric role, or the device has no Control Point and so cannot take
//! control.
//!
//! The vocabulary lives here, once (CORE RULE, core once): the application
//! layer's refusal, the error DTO and the UI copy all read the same words, so
//! none of them can drift. The wire reason the refusal used to carry is not
//! part of it — the DTO answers the word and its copy key and the sheet
//! prints the catalogue sentence.

use std::fmt;

/// Why a DEV-04 role assignment was refused (#554).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoleRefusal {
    /// Another device holds the control role (operator answer 2026-12-29):
    /// assigning `control` to this device is refused while it is held.
    ControlHeld,
    /// The control trainer keeps `control` while it is connected: no
    /// hand-over between two connected trainers.
    ControlKept,
    /// The device does not measure the metric the role names.
    MetricMissing,
    /// The device has no Control Point, so it cannot take `control`.
    NotControllable,
}

impl RoleRefusal {
    /// Every reason, in the fixed order the contract lists them.
    pub const ALL: [RoleRefusal; 4] = [
        RoleRefusal::ControlHeld,
        RoleRefusal::ControlKept,
        RoleRefusal::MetricMissing,
        RoleRefusal::NotControllable,
    ];

    /// The contract word (`controlHeld`, `controlKept`, `metricMissing`,
    /// `notControllable`): what the error DTO carries as `reason` and what
    /// the UI keys its copy on. The vocabulary lives here so application
    /// layer, DTO and UI cannot drift.
    pub const fn word(self) -> &'static str {
        match self {
            RoleRefusal::ControlHeld => "controlHeld",
            RoleRefusal::ControlKept => "controlKept",
            RoleRefusal::MetricMissing => "metricMissing",
            RoleRefusal::NotControllable => "notControllable",
        }
    }

    /// The copy key of this reason (`screens.devices.roleSheet.refused.<word>`):
    /// the one entry of the UI's string table that carries the athlete-language
    /// refusal line. One key per word, so the UI never maps words itself.
    pub const fn copy_key(self) -> &'static str {
        match self {
            RoleRefusal::ControlHeld => "screens.devices.roleSheet.refused.controlHeld",
            RoleRefusal::ControlKept => "screens.devices.roleSheet.refused.controlKept",
            RoleRefusal::MetricMissing => "screens.devices.roleSheet.refused.metricMissing",
            RoleRefusal::NotControllable => "screens.devices.roleSheet.refused.notControllable",
        }
    }

    /// The one-line English sentence for the athlete: what happened and what
    /// to do next — the copy the sheet prints, never a wire reason.
    pub const fn sentence(self) -> &'static str {
        match self {
            RoleRefusal::ControlHeld => "Another device now holds Control. Choose another role.",
            RoleRefusal::ControlKept => "The control trainer keeps Control while it is connected.",
            RoleRefusal::MetricMissing => "This device does not measure that metric.",
            RoleRefusal::NotControllable => {
                "This device cannot take Control — it has no Control Point."
            }
        }
    }

    /// Parse a contract word back into the reason, `None` for an unknown
    /// word.
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|reason| reason.word() == value)
    }
}

impl fmt::Display for RoleRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.sentence())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// DEV-04 (#554): every refused role answers one word of the shared
    /// vocabulary — a closed set of four words, each with its copy key and an
    /// English sentence; the wire reason of the old refusal is not one of
    /// them.
    #[test]
    fn dev04_a_refused_role_answers_one_named_reason_word() {
        assert_eq!(RoleRefusal::ALL.len(), 4);
        for reason in RoleRefusal::ALL {
            assert_eq!(
                RoleRefusal::parse(reason.word()),
                Some(reason),
                "the word round-trips: {}",
                reason.word()
            );
            assert_eq!(
                reason.copy_key(),
                format!("screens.devices.roleSheet.refused.{}", reason.word())
            );
            let sentence = reason.sentence();
            assert!(
                sentence.starts_with(|c: char| c.is_ascii_uppercase()),
                "{sentence}"
            );
            assert!(sentence.ends_with('.'), "{sentence}");
            assert!(
                !sentence.contains("another device already holds"),
                "{sentence}"
            );
            assert!(!sentence.contains("role assignment refused"), "{sentence}");
        }
        assert_eq!(RoleRefusal::parse("unknown"), None);
    }

    /// DEV-04 (#554): the words are distinct, so a contract word identifies
    /// exactly one refusal reason.
    #[test]
    fn dev04_the_role_refusal_words_are_distinct() {
        for (index, reason) in RoleRefusal::ALL.iter().enumerate() {
            for other in RoleRefusal::ALL.iter().skip(index + 1) {
                assert_ne!(reason.word(), other.word());
                assert_ne!(reason.copy_key(), other.copy_key(), "{}", reason.word());
                assert_ne!(reason.sentence(), other.sentence(), "{}", reason.word());
            }
        }
    }

    /// DEV-04 (#554): the display of a reason is its athlete sentence, so an
    /// error's own text never carries a wire promise.
    #[test]
    fn dev04_a_reason_displays_its_sentence() {
        assert_eq!(
            RoleRefusal::ControlHeld.to_string(),
            RoleRefusal::ControlHeld.sentence()
        );
        assert_eq!(
            RoleRefusal::NotControllable.to_string(),
            "This device cannot take Control — it has no Control Point."
        );
    }
}
