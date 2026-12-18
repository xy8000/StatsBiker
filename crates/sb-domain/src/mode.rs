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
