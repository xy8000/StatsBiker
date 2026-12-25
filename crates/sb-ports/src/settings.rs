//! The athlete-settings port (PLT-17, WKT-16, WKT-17, WKT-21, ADR-0007).
//!
//! The values the athlete confirms live in the client's local store and are
//! readable and writable with no other device present: the base FTP (with the
//! WKT-16 flag that it is still the 200 W default), the stored start scale
//! `n0` (WKT-19, additive percent offset), the remembered control mode
//! (WKT-17), the three audio categories (WKT-21), the athlete's max HR with
//! its source (`Option<MaxHr>`, ANA-12, BE-39), the retention policy
//! (`RetentionPolicy`, DATA-09, BE-42 — `keepForever` on a fresh store) and
//! the athlete's own display name (empty on a fresh store — there is no
//! default name).
//! Max HR has **no default**: a fresh store reads `None` until the athlete
//! enters one or estimates it from age, and every patch that does not name it
//! keeps the stored pair; the same holds for the retention policy: a patch
//! that does not name it keeps the stored word.
//!
//! **Transaction boundary (NFR-32, NFR-33).** One [`SettingsPort::save`] call
//! is one unit of work: the adapter writes every field of the patch in a
//! single transaction and returns the stored record only after commit. The
//! application never sees a `begin`/`commit` pair — the same rule as
//! `RideLogPort::append` (ADR-0007).
//!
//! A corrupt stored value or a schema version newer than the binary knows is
//! a loud [`PortError`], never a silent default (PLT-09).

pub use sb_domain::ControlMode;
use sb_domain::{DeviceId, MaxHr, Metric, SCALE_DEFAULT_N, SourcePriority, Watt};

use crate::error::PortError;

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

/// The retention policy of DATA-09 (Q29 = a, BE-42): the words `keepForever`
/// (the default — nothing is ever deleted automatically, NFR-15),
/// `months12` and `months6`, stored as the same camelCase string literals the
/// RC-07 contract carries. No other value is admitted by the settings table's
/// CHECK or by [`RetentionPolicy::parse`].
///
/// The policy is **a setting, not an action**: storing `months12` or
/// `months6` deletes nothing. The eligible rides are counted by
/// [`crate::RetentionPort::retention_preview`] and only an explicit,
/// confirmed `delete_ride` on each ride removes rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RetentionPolicy {
    /// Keep the raw log forever — the fresh-store default (NFR-15).
    #[default]
    KeepForever,
    /// Rides older than 12 calendar months are eligible.
    Months12,
    /// Rides older than 6 calendar months are eligible.
    Months6,
}

impl RetentionPolicy {
    /// The three policies in the order the settings route offers them
    /// (UI-31): `Keep raw forever`, `12 months`, `6 months`.
    pub const ALL: [RetentionPolicy; 3] = [
        RetentionPolicy::KeepForever,
        RetentionPolicy::Months12,
        RetentionPolicy::Months6,
    ];

    /// The wire/storage word (RC-07): `keepForever`, `months12` or `months6`.
    pub const fn word(self) -> &'static str {
        match self {
            RetentionPolicy::KeepForever => "keepForever",
            RetentionPolicy::Months12 => "months12",
            RetentionPolicy::Months6 => "months6",
        }
    }

    /// Parse the stored/wire word back; any other value is `None` (a corrupt
    /// stored row is a loud [`PortError::Store`], never a silent default).
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "keepForever" => Some(RetentionPolicy::KeepForever),
            "months12" => Some(RetentionPolicy::Months12),
            "months6" => Some(RetentionPolicy::Months6),
            _ => None,
        }
    }

    /// The age window of the policy in calendar months; `None` for
    /// `keepForever`, which never makes a ride eligible.
    pub const fn months(self) -> Option<u32> {
        match self {
            RetentionPolicy::KeepForever => None,
            RetentionPolicy::Months12 => Some(12),
            RetentionPolicy::Months6 => Some(6),
        }
    }
}

/// The athlete's stored values as one record (PLT-17).
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// The athlete's max HR and where it came from (ANA-12, BE-39): `None` on
    /// a fresh store — there is no default.
    pub max_hr: Option<MaxHr>,
    /// The durable retention policy (DATA-09, Q29 = a, BE-42): `keepForever`
    /// on a fresh store — nothing is ever deleted automatically (NFR-15).
    pub retention_policy: RetentionPolicy,
    /// The athlete's own display name as stored (operator request
    /// 2026-12-20): trimmed, at most `ATHLETE_NAME_MAX_CHARS` characters; the
    /// empty string means "no name" — there is no default.
    pub athlete_name: String,
}

impl Default for AthleteSettings {
    /// The fresh-store defaults of WKT-16, WKT-17, WKT-19, WKT-21 and DATA-09:
    /// FTP 200 W flagged as default, start scale 100 % (`n0 = 0`), mode ERG,
    /// all three audio categories on, retention `keepForever` and no athlete
    /// name.
    fn default() -> Self {
        Self {
            ftp_w: Watt::saturating(200),
            ftp_is_default: true,
            start_scale_n: SCALE_DEFAULT_N,
            control_mode: ControlMode::Erg,
            audio_categories: AudioCategories::ALL_ON,
            max_hr: None,
            retention_policy: RetentionPolicy::KeepForever,
            athlete_name: String::new(),
        }
    }
}

/// A partial write: `None` leaves the stored value untouched. Writing `ftp_w`
/// clears `ftp_is_default` (WKT-16); writing `max_hr` stores the value and its
/// source together (ANA-12, BE-39), a patch that leaves it `None` keeps the
/// stored max HR; writing `retention_policy` stores the policy durably
/// (DATA-09, BE-42) and deletes nothing (NFR-15); writing `athlete_name`
/// stores the already-normalised name — `Some("")` clears it (no name) while
/// `None` keeps the stored one.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SettingsPatch {
    pub ftp_w: Option<Watt>,
    pub start_scale_n: Option<i16>,
    pub control_mode: Option<ControlMode>,
    pub audio_categories: Option<AudioCategories>,
    pub max_hr: Option<MaxHr>,
    pub retention_policy: Option<RetentionPolicy>,
    pub athlete_name: Option<String>,
}

pub trait SettingsPort {
    /// Read the stored athlete values. A missing row, a corrupt value or a
    /// schema version newer than this build is an error, not a default.
    fn load(&self) -> Result<AthleteSettings, PortError>;

    /// Apply `patch` in one transaction and return the stored record after
    /// commit. Fields left `None` keep their value; an out-of-range
    /// `start_scale_n` is refused and changes nothing.
    fn save(&mut self, patch: &SettingsPatch) -> Result<AthleteSettings, PortError>;

    /// Read the stored per-metric source priority (DEV-04, BE-16): an empty
    /// priority on a fresh store, the operator's ordering otherwise. A corrupt
    /// row or an unknown metric word is a loud [`PortError::Store`].
    fn load_source_priority(&self) -> Result<SourcePriority, PortError>;

    /// Replace one metric's ordered device list in one transaction and return
    /// the stored priority after commit (DEV-04, BE-16). An empty list clears
    /// that metric's custom order; a duplicate id is refused and changes
    /// nothing.
    fn save_metric_priority(
        &mut self,
        metric: Metric,
        order: &[DeviceId],
    ) -> Result<SourcePriority, PortError>;

    /// Whether the first-run setup step has been completed on this store
    /// (BE-79, PLT-21, §8.11): `false` on a fresh store, `true` once
    /// [`SettingsPort::mark_first_run_done`] has committed. The `first_run_done`
    /// setting is the per-installation flag the setup route reads — it is not
    /// part of [`AthleteSettings`] and is excluded from the full-store
    /// document as an operational row (a restore into a fresh instance starts
    /// at the first-run step). A missing or corrupt stored flag is a loud
    /// [`PortError::Store`], never a silent default (PLT-09).
    fn first_run_done(&self) -> Result<bool, PortError>;

    /// Mark the first-run setup step done (BE-79, PLT-21) in one durable
    /// transaction (NFR-33) and answer the stored `true`. Only
    /// `complete_setup` writes it; a second call keeps it `true`.
    fn mark_first_run_done(&mut self) -> Result<bool, PortError>;
}
