//! The athlete-settings use case (PLT-17, WKT-16, WKT-17, WKT-19, WKT-21).
//!
//! The use case owns the athlete-facing rules and the port performs the
//! durable write. It knows no path, no SQL and no file handle: the store is
//! whatever implements [`SettingsPort`].
//!
//! * **[`Settings::set_ftp`]** persists a confirmed FTP immediately and lets
//!   the store clear `ftp_is_default` (WKT-16). When the value applies to the
//!   running plan (next segment boundary, NFR-33) is the session host's job.
//! * **[`Settings::set_start_scale_n`]** clamps to the 50–200 % range
//!   (WKT-19); [`Settings::set_start_scale_percent`] converts the wire unit
//!   (percent) to the stored additive offset `n0 = percent - 100`.
//! * **[`Settings::set_control_mode`]** remembers the mode a workout starts
//!   in (WKT-17).
//! * **[`Settings::set_audio_categories`]** stores the three tone switches
//!   (WKT-21).
//! * **[`Settings::set_max_hr_measured`]** and
//!   **[`Settings::set_max_hr_estimate_from_age`]** store the athlete's max HR
//!   with its source (ANA-12, BE-30, BE-39): a measured value as typed, or
//!   `220 − age` behind the explicit estimate action, always stored as
//!   `estimated`. There is no default; a fresh store has no max HR.
//! * **[`Settings::set_retention_policy`]** stores the durable retention
//!   policy word (DATA-09, Q29 = a, BE-42): `keepForever` on a fresh store,
//!   `months12` or `months6`. A setting, not an action — it deletes nothing
//!   (NFR-15).

use sb_domain::{
    MaxHr, SCALE_MAX_N, SCALE_MIN_N, SourcePriority, Watt, clamp_scale_n, estimate_max_hr,
};
use sb_ports::{
    AthleteSettings, AudioCategories, ControlMode, RetentionPolicy, SettingsPatch, SettingsPort,
};

use crate::error::AppError;

/// The athlete-settings use case over one [`SettingsPort`].
pub struct Settings<'a> {
    port: &'a mut dyn SettingsPort,
}

impl<'a> Settings<'a> {
    pub fn new(port: &'a mut dyn SettingsPort) -> Self {
        Self { port }
    }

    /// Read the stored values. Adapter errors (a corrupt value, a schema from
    /// the future) propagate unchanged; the UI never sees a silent default.
    pub fn load(&self) -> Result<AthleteSettings, AppError> {
        Ok(self.port.load()?)
    }

    /// Apply a partial write in one port call (one transaction, NFR-33). The
    /// stored start scale is clamped to 50–200 % before it reaches the port.
    pub fn apply(&mut self, patch: &SettingsPatch) -> Result<AthleteSettings, AppError> {
        let mut normalized = *patch;
        if let Some(n) = normalized.start_scale_n {
            normalized.start_scale_n = Some(clamp_scale_n(n));
        }
        Ok(self.port.save(&normalized)?)
    }

    /// A confirmed FTP write (WKT-16): durable when this call returns, and the
    /// store clears the default flag from the first confirmed value.
    pub fn set_ftp(&mut self, ftp_w: Watt) -> Result<AthleteSettings, AppError> {
        self.apply(&SettingsPatch {
            ftp_w: Some(ftp_w),
            ..SettingsPatch::default()
        })
    }

    /// Write the stored start scale offset `n0` (WKT-19); clamped to the
    /// 50–200 % range.
    pub fn set_start_scale_n(&mut self, n0: i16) -> Result<AthleteSettings, AppError> {
        self.apply(&SettingsPatch {
            start_scale_n: Some(n0),
            ..SettingsPatch::default()
        })
    }

    /// Write the stored start scale in the IPC/wire unit of integer percent
    /// (100 = base FTP): the use case converts to the additive offset
    /// `n0 = percent - 100` and clamps to 50–200 % (WKT-19).
    pub fn set_start_scale_percent(&mut self, percent: u16) -> Result<AthleteSettings, AppError> {
        let offset = i32::from(percent) - 100;
        let clamped = offset.clamp(i32::from(SCALE_MIN_N), i32::from(SCALE_MAX_N)) as i16;
        self.set_start_scale_n(clamped)
    }

    /// Remember the mode a workout starts in (WKT-17).
    pub fn set_control_mode(&mut self, mode: ControlMode) -> Result<AthleteSettings, AppError> {
        self.apply(&SettingsPatch {
            control_mode: Some(mode),
            ..SettingsPatch::default()
        })
    }

    /// Persist the three audio categories (WKT-21).
    pub fn set_audio_categories(
        &mut self,
        audio: AudioCategories,
    ) -> Result<AthleteSettings, AppError> {
        self.apply(&SettingsPatch {
            audio_categories: Some(audio),
            ..SettingsPatch::default()
        })
    }

    /// Store the athlete's typed max HR as `measured` (ANA-12, BE-30, BE-39).
    /// Outside `1…=255` bpm the domain refuses the value and nothing is
    /// written; every other stored setting keeps its value.
    pub fn set_max_hr_measured(&mut self, bpm: u16) -> Result<AthleteSettings, AppError> {
        let max_hr = MaxHr::measured(bpm)?;
        self.set_max_hr(max_hr)
    }

    /// Estimate max HR from age with the `220 − age` rule of ANA-12 and store
    /// it as `estimated` — never as a measurement (BE-30, BE-39). Age is
    /// accepted in `20…=90`; outside it the domain refuses the estimate and
    /// nothing is written.
    pub fn set_max_hr_estimate_from_age(&mut self, age: u8) -> Result<AthleteSettings, AppError> {
        let max_hr = estimate_max_hr(age)?;
        self.set_max_hr(max_hr)
    }

    /// Write one max HR value (bpm + source) through the port; other stored
    /// settings keep their value.
    pub fn set_max_hr(&mut self, max_hr: MaxHr) -> Result<AthleteSettings, AppError> {
        self.apply(&SettingsPatch {
            max_hr: Some(max_hr),
            ..SettingsPatch::default()
        })
    }

    /// Store the durable retention policy (DATA-09, Q29 = a, BE-42) in one
    /// port transaction (NFR-33); every other stored setting keeps its value.
    /// A setting, not an action: `months12` or `months6` deletes nothing
    /// (NFR-15) — the eligible rides are counted by
    /// [`crate::retention_preview`] and only an explicit confirmed
    /// [`crate::delete_ride`] removes a ride.
    pub fn set_retention_policy(
        &mut self,
        policy: RetentionPolicy,
    ) -> Result<AthleteSettings, AppError> {
        self.apply(&SettingsPatch {
            retention_policy: Some(policy),
            ..SettingsPatch::default()
        })
    }

    /// Read the stored per-metric source priority (DEV-04, BE-16).
    pub fn load_source_priority(&self) -> Result<SourcePriority, AppError> {
        Ok(self.port.load_source_priority()?)
    }

    /// Replace one metric's ordered source list in one durable transaction
    /// (DEV-04, BE-16). The domain validates distinct, non-empty ids; a
    /// refused order changes nothing.
    pub fn set_metric_priority(
        &mut self,
        metric: sb_domain::Metric,
        order: &[sb_domain::DeviceId],
    ) -> Result<SourcePriority, AppError> {
        let mut candidate = self.port.load_source_priority()?;
        candidate.set_order(metric, order.to_vec())?;
        Ok(self.port.save_metric_priority(metric, order)?)
    }
}
