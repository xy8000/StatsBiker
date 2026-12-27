//! The athlete settings: the stored record, the partial write, the read view
//! and the pure rules a settings change follows (PLT-17, WKT-16, WKT-17,
//! WKT-19, WKT-21, ANA-12, DATA-09, NFR-33).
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
//!
//! This module owns the pure rules so the use case, the adapter and the
//! session host read them instead of re-deriving them:
//!
//! * [`normalize_settings_patch`] clamps the start scale to 50–200 % and
//!   trims/validates an athlete name — the rejection rule lives here, not in
//!   the adapter;
//! * [`apply_settings_patch`] applies a patch to a stored record in one pure
//!   step (NFR-33): a confirmed FTP stores the value and clears the WKT-16
//!   default flag, `None` fields keep their stored value, and an invalid field
//!   refuses the whole patch without changing anything;
//! * [`athlete_settings_view`] derives the settings screen's read model:
//!   effective FTP at the stored start scale, the five HR bands of the stored
//!   max HR (empty when max HR is unset), the seven power zones and the Sweet
//!   Spot band;
//! * [`RunningSettings`] is what a settings change does to a **running** ride
//!   (operator rule 2026-12-27): an FTP or max-HR change acts immediately —
//!   the running scale re-bases against the new effective FTP (`n = n0 + d`
//!   carries over) and the five HR zones re-derive from the new max HR. A
//!   `start_scale_n` in the patch never rewrites the running ride's own start
//!   offset (WKT-19).

use crate::athlete_name::normalize_athlete_name;
use crate::error::DomainError;
use crate::execution::momentary_target;
use crate::hr_zone::{HrZoneBand, MaxHr};
pub use crate::mode::ControlMode;
use crate::plan::Block;
use crate::scale::{FtpScale, SCALE_DEFAULT_N, clamp_scale_n};
use crate::workout::{FTP_DEFAULT_W, Target, Watt};
use crate::zone::{PowerBandRange, PowerZoneRange, power_zone_ranges, sweet_spot_range};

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
/// `months6` deletes nothing. The eligible rides are counted by the
/// retention preview use case and only an explicit, confirmed `delete_ride`
/// on each ride removes rows.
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
    /// stored row is a loud [`crate::DomainError`], never a silent default).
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
            ftp_w: Watt::saturating(FTP_DEFAULT_W),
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
/// stores the normalised name — `Some("")` clears it (no name) while `None`
/// keeps the stored one.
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

/// Normalise a partial settings write before it is applied (NFR-33, WKT-19):
/// the start scale `n0` is clamped to the 50–200 % range (the WKT-08 shape:
/// the nearest valid value, never an error) and a typed athlete name is
/// trimmed and validated through the domain rule — a control character or a
/// name longer than `ATHLETE_NAME_MAX_CHARS` refuses the whole patch. The
/// rejection rule lives here, not in an adapter.
pub fn normalize_settings_patch(patch: &SettingsPatch) -> Result<SettingsPatch, DomainError> {
    let mut normalized = patch.clone();
    if let Some(n) = normalized.start_scale_n {
        normalized.start_scale_n = Some(clamp_scale_n(n));
    }
    if let Some(name) = normalized.athlete_name.take() {
        normalized.athlete_name = Some(normalize_athlete_name(&name)?);
    }
    Ok(normalized)
}

/// Apply a partial write to a stored record in one pure step (NFR-33,
/// WKT-16, ANA-12, DATA-09):
///
/// * a confirmed FTP is stored and clears the WKT-16 default flag from the
///   first confirmed value on;
/// * fields left `None` keep their stored value;
/// * an invalid field refuses the whole patch — nothing changes.
pub fn apply_settings_patch(
    current: &AthleteSettings,
    patch: &SettingsPatch,
) -> Result<AthleteSettings, DomainError> {
    // Validate and normalise the whole patch first: one invalid field refuses
    // the patch and nothing of it is applied (NFR-33).
    let patch = normalize_settings_patch(patch)?;
    let mut stored = current.clone();
    if let Some(ftp) = patch.ftp_w {
        stored.ftp_w = ftp;
        stored.ftp_is_default = false;
    }
    if let Some(n) = patch.start_scale_n {
        stored.start_scale_n = n;
    }
    if let Some(mode) = patch.control_mode {
        stored.control_mode = mode;
    }
    if let Some(audio) = patch.audio_categories {
        stored.audio_categories = audio;
    }
    if let Some(max_hr) = patch.max_hr {
        stored.max_hr = Some(max_hr);
    }
    if let Some(policy) = patch.retention_policy {
        stored.retention_policy = policy;
    }
    if let Some(name) = patch.athlete_name {
        stored.athlete_name = name;
    }
    Ok(stored)
}

/// The athlete-settings read model behind the `athlete_settings` command
/// (BE-40, UI-30, ANA-12, ANA-11): the stored values with the derived values
/// the screen prints — the effective FTP at the stored start scale, the max-HR
/// source word, the five heart-rate bands derived from the stored max HR
/// (empty when max HR is unset) and the seven fixed power zones of ANA-11
/// with their `% FTP` and watt ranges at the stored FTP plus the named Sweet
/// Spot band.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AthleteSettingsView {
    pub ftp_w: u16,
    pub ftp_is_default: bool,
    pub start_scale_percent: u16,
    pub effective_ftp_w: u16,
    pub control_mode: &'static str,
    pub max_hr_bpm: Option<u8>,
    pub max_hr_source: Option<&'static str>,
    pub hr_zones: Vec<HrZoneBand>,
    /// The seven fixed ANA-11 power zones in Z1 → Z7 order with the `% FTP`
    /// and watt ranges at `ftp_w`.
    pub power_zones: Vec<PowerZoneRange>,
    /// The Sweet Spot band (88–94 % FTP) as a named band with its watt range
    /// at `ftp_w` — never an eighth zone (ANA-11).
    pub sweet_spot: PowerBandRange,
    /// The athlete's own display name: trimmed, at most
    /// `ATHLETE_NAME_MAX_CHARS` characters; the empty string means
    /// "no name".
    pub athlete_name: String,
}

/// Project one stored [`AthleteSettings`] record into the read model: the
/// effective FTP is the base FTP at the stored start scale, the five bands
/// are BE-30's `hr_zones` of the stored max HR (never a default band set) and
/// the power zones and Sweet Spot band are the fixed ANA-11 ranges at the
/// stored FTP.
pub fn athlete_settings_view(settings: &AthleteSettings) -> AthleteSettingsView {
    let scale = FtpScale::starting_at(settings.ftp_w, settings.start_scale_n);
    AthleteSettingsView {
        ftp_w: settings.ftp_w.value(),
        ftp_is_default: settings.ftp_is_default,
        start_scale_percent: scale.start_percent(),
        effective_ftp_w: scale.effective_ftp().value(),
        control_mode: settings.control_mode.as_str(),
        max_hr_bpm: settings.max_hr.map(MaxHr::bpm),
        max_hr_source: settings.max_hr.map(|max_hr| max_hr.source().word()),
        hr_zones: settings
            .max_hr
            .and_then(MaxHr::zones)
            .map(|bands| bands.to_vec())
            .unwrap_or_default(),
        power_zones: power_zone_ranges(settings.ftp_w).to_vec(),
        sweet_spot: sweet_spot_range(settings.ftp_w),
        athlete_name: settings.athlete_name.clone(),
    }
}

/// The settings a running ride executes with: its live scale (base FTP, stored
/// start offset `n0` and the ride's own steps `d`) and the max HR in force with
/// its source.
///
/// Operator rule 2026-12-27: a settings change during a running ride acts
/// **immediately** — the running target is re-priced against the new effective
/// FTP and the five HR zones re-derive from the new max HR; it does not wait
/// for the next segment boundary or the next ride.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunningSettings {
    scale: FtpScale,
    max_hr: Option<MaxHr>,
}

impl RunningSettings {
    /// The running ride starts with the ride's own scale and the max HR stored
    /// at Start.
    pub fn new(scale: FtpScale, max_hr: Option<MaxHr>) -> Self {
        Self { scale, max_hr }
    }

    /// The scale in force right now.
    pub fn scale(&self) -> FtpScale {
        self.scale
    }

    /// The max HR in force right now (value and source together).
    pub fn max_hr(&self) -> Option<MaxHr> {
        self.max_hr
    }

    /// The five heart-rate bands of the max HR in force; empty when no max HR
    /// is stored (ANA-12).
    pub fn hr_zones(&self) -> Vec<HrZoneBand> {
        self.max_hr
            .and_then(MaxHr::zones)
            .map(|bands| bands.to_vec())
            .unwrap_or_default()
    }

    /// Apply a confirmed settings write to the running ride at once:
    ///
    /// * an FTP change re-bases the scale immediately on the new base with
    ///   `n = n0 + d` carried over, so the very next resolution of the running
    ///   target uses the new effective FTP;
    /// * a max-HR change replaces the max HR (value + source) immediately, so
    ///   [`RunningSettings::hr_zones`] answers the five bands of the new value;
    /// * a `start_scale_n` in the patch never rewrites the ride's own start
    ///   offset (WKT-19);
    /// * an invalid field refuses the whole patch and changes nothing.
    pub fn apply_patch(self, patch: &SettingsPatch) -> Result<Self, DomainError> {
        // One invalid field refuses the whole patch; nothing changes.
        let patch = normalize_settings_patch(patch)?;
        // An FTP change re-bases the running scale at once with `n = n0 + d`
        // carried over; a `start_scale_n` in the patch is the stored setting
        // for the next ride and never rewrites this ride's own start offset.
        let scale = match patch.ftp_w {
            Some(ftp) => self.scale.with_base(ftp),
            None => self.scale,
        };
        let max_hr = match patch.max_hr {
            Some(max_hr) => Some(max_hr),
            None => self.max_hr,
        };
        Ok(Self { scale, max_hr })
    }

    /// Resolve one target against the scale in force right now.
    pub fn resolve(&self, target: Target) -> Result<Watt, DomainError> {
        self.scale.resolve(target)
    }

    /// The momentary target of `block` at `elapsed_ms` against the scale in
    /// force right now — the re-priced running target after an FTP change.
    pub fn target_at(&self, block: &Block, elapsed_ms: i64) -> Result<Watt, DomainError> {
        momentary_target(block, &self.scale, elapsed_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hr_zone::{MaxHrSource, estimate_max_hr, hr_zones};
    use crate::plan::{SegmentKind, TargetSpec};
    use crate::scale::{SCALE_MAX_N, SCALE_MIN_N};

    fn watts(value: u16) -> Watt {
        Watt::new(value).unwrap()
    }

    fn work_block(percent: u16) -> Block {
        Block {
            index: 0,
            label: "Work".to_owned(),
            kind: SegmentKind::Work,
            duration_s: 60,
            target: TargetSpec::Power(Target::PercentFtp(percent)),
            cadence_rpm: None,
        }
    }

    #[test]
    fn a_confirmed_ftp_write_is_stored_and_clears_the_default_flag() {
        let fresh = AthleteSettings::default();
        assert_eq!(fresh.ftp_w, watts(200));
        assert!(
            fresh.ftp_is_default,
            "WKT-16: a fresh store is the 200 W default"
        );

        let stored = apply_settings_patch(
            &fresh,
            &SettingsPatch {
                ftp_w: Some(watts(250)),
                ..SettingsPatch::default()
            },
        )
        .unwrap();
        assert_eq!(stored.ftp_w, watts(250));
        assert!(
            !stored.ftp_is_default,
            "WKT-16: the default flag falls from the first confirmed value"
        );

        // A second confirmed write keeps the flag off and stores the new value.
        let again = apply_settings_patch(
            &stored,
            &SettingsPatch {
                ftp_w: Some(watts(275)),
                ..SettingsPatch::default()
            },
        )
        .unwrap();
        assert_eq!(again.ftp_w, watts(275));
        assert!(!again.ftp_is_default);
    }

    #[test]
    fn an_ftp_change_while_running_reprices_the_current_target_immediately() {
        let scale = FtpScale::starting_at(watts(200), SCALE_DEFAULT_N);
        let ride = RunningSettings::new(scale, None);
        let block = work_block(90);

        assert_eq!(
            ride.target_at(&block, 10_000).unwrap(),
            watts(180),
            "90 % of the 200 W base before the change"
        );

        // The athlete confirms 250 W mid-block: the running target is re-priced
        // at once — no segment boundary, no next ride (operator 2026-12-27).
        let changed = ride
            .apply_patch(&SettingsPatch {
                ftp_w: Some(watts(250)),
                ..SettingsPatch::default()
            })
            .unwrap();
        assert_eq!(changed.scale().base(), watts(250));
        assert_eq!(
            changed.target_at(&block, 10_000).unwrap(),
            watts(225),
            "90 % of 250 W at once, at the same elapsed block time"
        );
        assert_eq!(changed.resolve(Target::PercentFtp(90)).unwrap(), watts(225));

        // The ride's own step count d carries over the change: n = n0 + d = 10.
        let mut stepped = scale;
        stepped.step(10);
        let riding = RunningSettings::new(stepped, None);
        assert_eq!(riding.target_at(&block, 10_000).unwrap(), watts(198));
        let rebased = riding
            .apply_patch(&SettingsPatch {
                ftp_w: Some(watts(250)),
                ..SettingsPatch::default()
            })
            .unwrap();
        assert_eq!(rebased.scale().percent(), 110, "d stays this ride's own");
        assert_eq!(
            rebased.target_at(&block, 10_000).unwrap(),
            watts(248),
            "90 % of 250 W at 110 % = 247.5 W, rounded half-up"
        );
    }

    #[test]
    fn a_max_hr_change_rederives_the_five_hr_zones_immediately() {
        let scale = FtpScale::starting_at(watts(200), SCALE_DEFAULT_N);
        let no_max_hr = RunningSettings::new(scale, None);
        assert!(
            no_max_hr.hr_zones().is_empty(),
            "ANA-12: no max HR means no bands"
        );

        let measured = no_max_hr
            .apply_patch(&SettingsPatch {
                max_hr: Some(MaxHr::measured(180).unwrap()),
                ..SettingsPatch::default()
            })
            .unwrap();
        assert_eq!(measured.hr_zones().len(), 5);
        assert_eq!(measured.hr_zones(), hr_zones(Some(180)).unwrap().to_vec());

        // A new max HR mid-ride re-derives the five bands at once.
        let estimated = measured
            .apply_patch(&SettingsPatch {
                max_hr: Some(MaxHr::estimated(190).unwrap()),
                ..SettingsPatch::default()
            })
            .unwrap();
        assert_eq!(estimated.max_hr().unwrap().bpm(), 190);
        assert_eq!(estimated.max_hr().unwrap().source(), MaxHrSource::Estimated);
        assert_eq!(estimated.hr_zones().len(), 5);
        assert_eq!(estimated.hr_zones(), hr_zones(Some(190)).unwrap().to_vec());
        assert_ne!(
            estimated.hr_zones(),
            measured.hr_zones(),
            "the bands move with the stored max HR"
        );
    }

    #[test]
    fn max_hr_measured_and_estimated_carry_their_source() {
        let fresh = AthleteSettings::default();
        assert_eq!(fresh.max_hr, None, "ANA-12: a fresh store has no max HR");

        let measured = apply_settings_patch(
            &fresh,
            &SettingsPatch {
                max_hr: Some(MaxHr::measured(185).unwrap()),
                ..SettingsPatch::default()
            },
        )
        .unwrap();
        let value = measured.max_hr.unwrap();
        assert_eq!(value.bpm(), 185);
        assert_eq!(value.source(), MaxHrSource::Measured);
        assert_eq!(value.source().word(), "measured");
        assert_eq!(
            athlete_settings_view(&measured).max_hr_source,
            Some("measured")
        );

        // The estimate rule of ANA-12: 220 - age, always stored as estimated.
        let estimate = estimate_max_hr(34).unwrap();
        assert_eq!(estimate.bpm(), 186);
        assert_eq!(estimate.source(), MaxHrSource::Estimated);
        let estimated = apply_settings_patch(
            &measured,
            &SettingsPatch {
                max_hr: Some(estimate),
                ..SettingsPatch::default()
            },
        )
        .unwrap();
        let value = estimated.max_hr.unwrap();
        assert_eq!(value.source(), MaxHrSource::Estimated);
        assert_eq!(
            athlete_settings_view(&estimated).max_hr_source,
            Some("estimated")
        );

        // Out-of-range values are refused by the domain rules.
        for bpm in [0u16, 256, 1000] {
            assert!(
                matches!(
                    MaxHr::measured(bpm),
                    Err(DomainError::MaxHrOutOfRange(v)) if v == bpm
                ),
                "1..=255 bpm only, got {bpm}"
            );
        }
        for age in [0u8, 19, 91, 255] {
            assert!(
                matches!(
                    estimate_max_hr(age),
                    Err(DomainError::MaxHrAgeOutOfRange(a)) if a == age
                ),
                "age 20..=90 only, got {age}"
            );
        }
    }

    #[test]
    fn the_start_scale_clamps_to_50_200_percent() {
        let fresh = AthleteSettings::default();
        for (raw, expected_n, expected_percent) in [
            (500, SCALE_MAX_N, 200u16),
            (100, SCALE_MAX_N, 200),
            (-500, SCALE_MIN_N, 50),
            (-50, SCALE_MIN_N, 50),
            (15, 15, 115),
            (0, 0, 100),
        ] {
            let applied = apply_settings_patch(
                &fresh,
                &SettingsPatch {
                    start_scale_n: Some(raw),
                    ..SettingsPatch::default()
                },
            )
            .unwrap();
            assert_eq!(applied.start_scale_n, expected_n, "raw {raw} %");
            let view = athlete_settings_view(&applied);
            assert_eq!(view.start_scale_percent, expected_percent, "raw {raw} %");
            assert_eq!(
                view.effective_ftp_w,
                200 * expected_percent / 100,
                "effective FTP follows the clamped start scale"
            );
        }
        assert_eq!(clamp_scale_n(1000), SCALE_MAX_N);
    }

    #[test]
    fn a_scale_change_never_rewrites_the_stored_start_offset() {
        // The stored start offset is 105 % (n0 = 5).
        let stored = apply_settings_patch(
            &AthleteSettings::default(),
            &SettingsPatch {
                start_scale_n: Some(5),
                ..SettingsPatch::default()
            },
        )
        .unwrap();
        assert_eq!(stored.start_scale_n, 5);

        // A ride starts at n0 = 5 and steps +3 % mid-ride: d = 3, n = 8,
        // while the start offset stays 5.
        let mut scale = FtpScale::starting_at(watts(200), stored.start_scale_n);
        scale.step(3);
        let riding = RunningSettings::new(scale, None);
        assert_eq!(
            riding.scale().start_n(),
            5,
            "WKT-19: n0 is untouched by a step"
        );
        assert_eq!(riding.scale().steps(), 3);
        assert_eq!(riding.scale().percent(), 108);
        assert_eq!(
            stored.start_scale_n, 5,
            "stepping the ride never writes back to the stored start offset"
        );

        // A patch changing the stored start scale never rewrites the running
        // ride's own start offset: the next ride starts at -30 %, this one
        // keeps n0 = 5 and d = 3.
        let patched = riding
            .apply_patch(&SettingsPatch {
                start_scale_n: Some(-30),
                ..SettingsPatch::default()
            })
            .unwrap();
        assert_eq!(patched.scale().start_n(), 5);
        assert_eq!(patched.scale().steps(), 3);
        assert_eq!(patched.scale().percent(), 108);

        let next = apply_settings_patch(
            &stored,
            &SettingsPatch {
                start_scale_n: Some(-30),
                ..SettingsPatch::default()
            },
        )
        .unwrap();
        assert_eq!(
            next.start_scale_n, -30,
            "the stored setting is for the next ride"
        );
    }

    #[test]
    fn an_invalid_patch_changes_nothing_and_valid_fields_are_kept_on_none() {
        let stored = apply_settings_patch(
            &AthleteSettings::default(),
            &SettingsPatch {
                ftp_w: Some(watts(250)),
                max_hr: Some(MaxHr::measured(185).unwrap()),
                athlete_name: Some("Ada".to_owned()),
                ..SettingsPatch::default()
            },
        )
        .unwrap();

        // Every field None keeps every stored value.
        let untouched = apply_settings_patch(&stored, &SettingsPatch::default()).unwrap();
        assert_eq!(
            untouched, stored,
            "None fields leave the stored value alone"
        );

        // One invalid field rejects the whole patch: the valid FTP and max-HR
        // changes of the same patch are not applied either (NFR-33).
        let invalid = SettingsPatch {
            ftp_w: Some(watts(300)),
            max_hr: Some(MaxHr::estimated(190).unwrap()),
            control_mode: Some(ControlMode::Sim),
            athlete_name: Some("a".repeat(crate::ATHLETE_NAME_MAX_CHARS + 1)),
            ..SettingsPatch::default()
        };
        let error = apply_settings_patch(&stored, &invalid).unwrap_err();
        assert!(matches!(error, DomainError::AthleteNameTooLong { .. }));
        assert_eq!(stored.ftp_w, watts(250));
        assert_eq!(stored.max_hr, Some(MaxHr::measured(185).unwrap()));
        assert_eq!(stored.control_mode, ControlMode::Erg);
        assert_eq!(stored.athlete_name, "Ada");

        // A control character is refused just as loudly.
        let control = SettingsPatch {
            ftp_w: Some(watts(300)),
            athlete_name: Some("Ada\nLovelace".to_owned()),
            ..SettingsPatch::default()
        };
        assert!(matches!(
            apply_settings_patch(&stored, &control).unwrap_err(),
            DomainError::AthleteNameControlChar
        ));

        // The running ride follows the same atomic rule: an invalid patch moves
        // neither its scale nor its max HR.
        let riding = RunningSettings::new(
            FtpScale::starting_at(watts(200), SCALE_DEFAULT_N),
            Some(MaxHr::measured(185).unwrap()),
        );
        assert!(riding.apply_patch(&invalid).is_err());
        assert_eq!(riding.scale().base(), watts(200));
        assert_eq!(riding.max_hr(), Some(MaxHr::measured(185).unwrap()));

        // normalize_settings_patch clamps the scale and trims the name.
        let normalized = normalize_settings_patch(&SettingsPatch {
            start_scale_n: Some(999),
            athlete_name: Some("  Ada Lovelace  ".to_owned()),
            ..SettingsPatch::default()
        })
        .unwrap();
        assert_eq!(normalized.start_scale_n, Some(SCALE_MAX_N));
        assert_eq!(normalized.athlete_name.as_deref(), Some("Ada Lovelace"));
    }

    #[test]
    fn an_athlete_name_is_trimmed_and_an_empty_name_clears() {
        let fresh = AthleteSettings::default();
        assert_eq!(fresh.athlete_name, "", "there is no default name");

        let named = apply_settings_patch(
            &fresh,
            &SettingsPatch {
                athlete_name: Some("  Ada Lovelace  ".to_owned()),
                ..SettingsPatch::default()
            },
        )
        .unwrap();
        assert_eq!(named.athlete_name, "Ada Lovelace", "the name is trimmed");
        assert_eq!(athlete_settings_view(&named).athlete_name, "Ada Lovelace");
        assert_eq!(named.ftp_w, watts(200), "other stored values keep theirs");
        assert!(named.ftp_is_default);

        // An empty or whitespace-only name clears the setting.
        for empty in ["", "   \t "] {
            let cleared = apply_settings_patch(
                &named,
                &SettingsPatch {
                    athlete_name: Some(empty.to_owned()),
                    ..SettingsPatch::default()
                },
            )
            .unwrap();
            assert_eq!(cleared.athlete_name, "", "input {empty:?} means no name");
            assert_eq!(athlete_settings_view(&cleared).athlete_name, "");
        }

        // The rejection rule lives in the domain: too long and control chars.
        let too_long = "a".repeat(crate::ATHLETE_NAME_MAX_CHARS + 1);
        assert!(matches!(
            apply_settings_patch(
                &named,
                &SettingsPatch {
                    athlete_name: Some(too_long),
                    ..SettingsPatch::default()
                }
            ),
            Err(DomainError::AthleteNameTooLong { .. })
        ));
        assert!(matches!(
            apply_settings_patch(
                &named,
                &SettingsPatch {
                    athlete_name: Some("Ada\nLovelace".to_owned()),
                    ..SettingsPatch::default()
                }
            ),
            Err(DomainError::AthleteNameControlChar)
        ));
        // 40 characters are accepted (counted in characters, not bytes).
        let longest = "ü".repeat(crate::ATHLETE_NAME_MAX_CHARS);
        assert_eq!(
            apply_settings_patch(
                &named,
                &SettingsPatch {
                    athlete_name: Some(longest.clone()),
                    ..SettingsPatch::default()
                }
            )
            .unwrap()
            .athlete_name,
            longest
        );
    }

    #[test]
    fn audio_categories_persist_independently() {
        let fresh = AthleteSettings::default();
        assert_eq!(fresh.audio_categories, AudioCategories::ALL_ON);
        assert_eq!(AudioCategories::default(), AudioCategories::ALL_ON);

        // Every combination of the three independent switches survives a
        // patch unchanged and leaves the other stored values alone.
        for countdown in [true, false] {
            for workout_end in [true, false] {
                for notice in [true, false] {
                    let audio = AudioCategories {
                        countdown,
                        workout_end,
                        notice,
                    };
                    let stored = apply_settings_patch(
                        &fresh,
                        &SettingsPatch {
                            audio_categories: Some(audio),
                            ..SettingsPatch::default()
                        },
                    )
                    .unwrap();
                    assert_eq!(stored.audio_categories, audio);
                    assert_eq!(stored.ftp_w, fresh.ftp_w);
                    assert!(stored.ftp_is_default);
                    assert_eq!(stored.max_hr, None);
                }
            }
        }

        // Turning one category off leaves the other two as they were.
        let quiet_notice = AudioCategories {
            countdown: true,
            workout_end: true,
            notice: false,
        };
        let stored = apply_settings_patch(
            &fresh,
            &SettingsPatch {
                audio_categories: Some(quiet_notice),
                ..SettingsPatch::default()
            },
        )
        .unwrap();
        assert!(stored.audio_categories.countdown);
        assert!(stored.audio_categories.workout_end);
        assert!(!stored.audio_categories.notice);
    }

    #[test]
    fn retention_policies_keep_their_words_and_bounds() {
        assert_eq!(RetentionPolicy::default(), RetentionPolicy::KeepForever);
        assert_eq!(
            RetentionPolicy::ALL.map(RetentionPolicy::word),
            ["keepForever", "months12", "months6"]
        );
        for policy in RetentionPolicy::ALL {
            assert_eq!(RetentionPolicy::parse(policy.word()), Some(policy));
        }
        assert_eq!(RetentionPolicy::parse("months3"), None);
        assert_eq!(RetentionPolicy::parse("KeepForever"), None);
        assert_eq!(RetentionPolicy::KeepForever.months(), None);
        assert_eq!(RetentionPolicy::Months12.months(), Some(12));
        assert_eq!(RetentionPolicy::Months6.months(), Some(6));

        let stored = apply_settings_patch(
            &AthleteSettings::default(),
            &SettingsPatch {
                retention_policy: Some(RetentionPolicy::Months6),
                ..SettingsPatch::default()
            },
        )
        .unwrap();
        assert_eq!(stored.retention_policy, RetentionPolicy::Months6);
        assert!(
            stored.ftp_is_default,
            "the policy write keeps the FTP default"
        );
    }

    #[test]
    fn the_settings_view_lists_five_bands_and_none_without_max_hr() {
        let fresh = athlete_settings_view(&AthleteSettings::default());
        assert_eq!(fresh.ftp_w, 200);
        assert!(fresh.ftp_is_default);
        assert_eq!(fresh.start_scale_percent, 100);
        assert_eq!(fresh.effective_ftp_w, 200);
        assert_eq!(fresh.control_mode, "erg");
        assert_eq!(fresh.max_hr_bpm, None);
        assert_eq!(fresh.max_hr_source, None);
        assert!(fresh.hr_zones.is_empty(), "no max HR => no bands");
        assert_eq!(fresh.athlete_name, "");
        assert_eq!(fresh.power_zones.len(), 7);
        assert_eq!(fresh.power_zones, power_zone_ranges(watts(200)).to_vec());
        assert_eq!(fresh.sweet_spot, sweet_spot_range(watts(200)));

        let stored = apply_settings_patch(
            &apply_settings_patch(
                &apply_settings_patch(
                    &AthleteSettings::default(),
                    &SettingsPatch {
                        ftp_w: Some(watts(225)),
                        ..SettingsPatch::default()
                    },
                )
                .unwrap(),
                &SettingsPatch {
                    start_scale_n: Some(10),
                    ..SettingsPatch::default()
                },
            )
            .unwrap(),
            &SettingsPatch {
                max_hr: Some(MaxHr::measured(185).unwrap()),
                control_mode: Some(ControlMode::Sim),
                athlete_name: Some("Ada".to_owned()),
                ..SettingsPatch::default()
            },
        )
        .unwrap();
        let view = athlete_settings_view(&stored);
        assert_eq!(view.ftp_w, 225);
        assert!(!view.ftp_is_default);
        assert_eq!(view.start_scale_percent, 110);
        assert_eq!(view.effective_ftp_w, 248, "225 W at 110 %");
        assert_eq!(view.control_mode, "sim");
        assert_eq!(view.max_hr_bpm, Some(185));
        assert_eq!(view.max_hr_source, Some("measured"));
        assert_eq!(view.hr_zones.len(), 5);
        assert_eq!(view.hr_zones, hr_zones(Some(185)).unwrap().to_vec());
        assert_eq!(view.power_zones, power_zone_ranges(watts(225)).to_vec());
        assert_eq!(view.sweet_spot, sweet_spot_range(watts(225)));
        assert_eq!(view.athlete_name, "Ada");

        // Both control-mode words and an estimated max HR reach the view.
        let estimated = apply_settings_patch(
            &stored,
            &SettingsPatch {
                max_hr: Some(estimate_max_hr(34).unwrap()),
                control_mode: Some(ControlMode::Erg),
                ..SettingsPatch::default()
            },
        )
        .unwrap();
        let view = athlete_settings_view(&estimated);
        assert_eq!(view.control_mode, "erg");
        assert_eq!(view.max_hr_bpm, Some(186));
        assert_eq!(view.max_hr_source, Some("estimated"));
        assert_eq!(view.hr_zones.len(), 5);
        assert_eq!(view.hr_zones[4].high_bpm, 186);
    }
}
