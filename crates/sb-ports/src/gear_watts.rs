//! Learned watts per gear of a trainer (WKT-26, operator decision 2026-12-23).
//!
//! The application learns, per trainer, how many watts a gear produces in SIM
//! and keeps that map in the settings store (SQLite, migration 0026). This
//! port is the edge the core reaches it through: `load` returns the stored
//! model of one device (an empty model when nothing was learned yet),
//! `store` writes a model in one transaction and answers with the stored
//! state, `clear` drops every row of a forgotten device.

use sb_domain::{DeviceId, GearWattModel};

use crate::error::PortError;

/// The per-trainer gear-wattage store port.
pub trait TrainerGearWattsPort {
    /// The learned wattages of `device_id`; an empty model when nothing is
    /// learned yet. A corrupt stored row (gear outside `0..=9`, `watts <= 0`)
    /// is a loud [`PortError::Store`].
    fn load_trainer_gear_watts(&self, device_id: &DeviceId) -> Result<GearWattModel, PortError>;

    /// Replace the learned wattages of `device_id` in one transaction
    /// (NFR-32, NFR-33) and answer with the stored model.
    fn store_trainer_gear_watts(
        &mut self,
        device_id: &DeviceId,
        model: &GearWattModel,
    ) -> Result<GearWattModel, PortError>;

    /// Delete every learned gear wattage of `device_id` (idempotent); called
    /// when a device is forgotten (BE-49).
    fn clear_trainer_gear_watts(&mut self, device_id: &DeviceId) -> Result<(), PortError>;
}
