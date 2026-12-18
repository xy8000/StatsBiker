//! The athlete-settings port (PLT-17, WKT-16, WKT-17, WKT-21, ADR-0007).
//!
//! The values the athlete confirms live in the client's local store and are
//! readable and writable with no other device present: the base FTP (with the
//! WKT-16 flag that it is still the 200 W default), the stored start scale
//! `n0` (WKT-19, additive percent offset), the remembered control mode
//! (WKT-17) and the three audio categories (WKT-21). `max_hr_bpm` is
//! deliberately absent — Q19 = a leaves it to ANA-12 (v0.4), where it arrives
//! with its own migration.
//!
//! **Transaction boundary (NFR-32, NFR-33).** One [`SettingsPort::save`] call
//! is one unit of work: the adapter writes every field of the patch in a
//! single transaction and returns the stored record only after commit. The
//! application never sees a `begin`/`commit` pair — the same rule as
//! `RideLogPort::append` (ADR-0007).
//!
//! A corrupt stored value or a schema version newer than the binary knows is
//! a loud [`PortError`], never a silent default (PLT-09).

use sb_domain::{SCALE_DEFAULT_N, Watt};

use crate::error::PortError;

/// The only two modes mode memory can hold (WKT-17, §9.1). The stored value is
/// what a workout **started** in; a mid-workout switch is a per-ride event and
/// never rewrites it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ControlMode {
    /// ERG, the target is enforced (the default on a fresh store).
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

/// The three independent audio categories of WKT-21. All on by default; a
/// switched-off category is silent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioCategories {
    pub countdown: bool,
    pub workout_end: bool,
    pub notice: bool,
}

impl AudioCategories {
    /// Every category on — the fresh-store default (WKT-21).
    pub const ALL_ON: Self = Self {
        countdown: true,
        workout_end: true,
        notice: true,
    };
}

impl Default for AudioCategories {
    fn default() -> Self {
        Self::ALL_ON
    }
}

/// The athlete's stored values as one record (PLT-17).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AthleteSettings {
    pub ftp_w: Watt,
    /// `true` until an FTP is confirmed for the first time (WKT-16): the
    /// 200 W default must stay labelled as a default wherever `% FTP` is shown.
    pub ftp_is_default: bool,
    /// The stored start scale as the additive offset `n0` (0 = 100 %,
    /// bounded 50–200 %, WKT-19).
    pub start_scale_n: i16,
    /// The remembered control mode (WKT-17).
    pub control_mode: ControlMode,
    /// The interval-signal categories (WKT-21).
    pub audio_categories: AudioCategories,
}

impl Default for AthleteSettings {
    /// The fresh-store defaults of WKT-16, WKT-17, WKT-19 and WKT-21: FTP
    /// 200 W flagged as default, start scale 100 % (`n0 = 0`), mode ERG, all
    /// three audio categories on.
    fn default() -> Self {
        Self {
            ftp_w: Watt::saturating(200),
            ftp_is_default: true,
            start_scale_n: SCALE_DEFAULT_N,
            control_mode: ControlMode::Erg,
            audio_categories: AudioCategories::ALL_ON,
        }
    }
}

/// A partial write: `None` leaves the stored value untouched. Writing `ftp_w`
/// clears `ftp_is_default` (WKT-16).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SettingsPatch {
    pub ftp_w: Option<Watt>,
    pub start_scale_n: Option<i16>,
    pub control_mode: Option<ControlMode>,
    pub audio_categories: Option<AudioCategories>,
}

pub trait SettingsPort {
    /// Read the stored athlete values. A missing row, a corrupt value or a
    /// schema version newer than this build is an error, not a default.
    fn load(&self) -> Result<AthleteSettings, PortError>;

    /// Apply `patch` in one transaction and return the stored record after
    /// commit. Fields left `None` keep their value; an out-of-range
    /// `start_scale_n` is refused and changes nothing.
    fn save(&mut self, patch: &SettingsPatch) -> Result<AthleteSettings, PortError>;
}
