//! The athlete-settings port (PLT-17, WKT-16, WKT-17, WKT-21, ADR-0007).
//!
//! The athlete's stored values, the partial write and the retention policy
//! word are domain types (`sb_domain::settings`): the record, its defaults,
//! the clamp and the athlete-name rule live in the domain, this port only
//! persists them.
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
pub use sb_domain::{AthleteSettings, AudioCategories, RetentionPolicy, SettingsPatch};
use sb_domain::{DeviceId, Metric, SourcePriority};

use crate::error::PortError;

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
