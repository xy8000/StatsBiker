//! Control-mode vocabulary (WKT-17, WKT-18, §9.1).
//!
//! Exactly two modes exist: **ERG**, where the target is enforced, and **SIM**,
//! where resistance or gears govern the trainer and the target is a reference.
//! Mode memory holds what a workout *started* in; a mid-workout switch is a
//! per-ride event and never rewrites the stored start mode.

/// The only two control modes mode memory and a ride header can hold (WKT-17).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ControlMode {
    /// ERG, the target is enforced (the fresh-store default).
    #[default]
    Erg,
    /// SIM, resistance or gears govern the trainer and the target is a reference.
    Sim,
}

impl ControlMode {
    /// The stable lower-case word of the IPC contract and the storage column.
    pub fn as_str(self) -> &'static str {
        match self {
            ControlMode::Erg => "erg",
            ControlMode::Sim => "sim",
        }
    }

    /// Parse the stored word. Anything else is corrupt data, not a default.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "erg" => Some(ControlMode::Erg),
            "sim" => Some(ControlMode::Sim),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_mode_word_round_trips_and_unknown_is_corrupt_not_default() {
        // WKT-17: exactly two modes, ERG is the fresh-store default.
        assert_eq!(ControlMode::default(), ControlMode::Erg);
        assert_eq!(ControlMode::Erg.as_str(), "erg");
        assert_eq!(ControlMode::Sim.as_str(), "sim");
        for mode in [ControlMode::Erg, ControlMode::Sim] {
            assert_eq!(
                ControlMode::parse(mode.as_str()),
                Some(mode),
                "the stored word round-trips"
            );
        }
        // Anything else is corrupt data, not a silent default: a mode memory
        // that holds another word must not quietly become ERG or SIM.
        for corrupt in [
            "",
            " ",
            "ERG",
            "SIM",
            "Sim",
            "Erg",
            "erg ",
            " erg",
            "erg\n",
            "sim\t",
            "0",
            "1",
            "resistance",
            "erg,sim",
            "erg;sim",
            "er\u{00e9}",
            "\0",
        ] {
            assert_eq!(
                ControlMode::parse(corrupt),
                None,
                "{corrupt:?} is corrupt data, never a default"
            );
        }
    }
}
