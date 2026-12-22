//! The sync-switch use case (BE-53, SYNC-16, D-V4-8).
//!
//! The use case owns the contract's word rules and the port performs the
//! durable write. It knows no path, no SQL and no file handle: the store is
//! whatever implements [`SyncSwitchesPort`]. All four switches are off on a
//! fresh store and stay off until the athlete turns one on; the use case never
//! invents an on and refuses an unknown destination or switch word loudly as a
//! permanent [`PortError::Store`] (never a silent default).
//!
//! The returned [`SyncSwitches`] is the stored record behind the RC-10
//! contract: the shell maps it to `SyncSwitchesDto` with the fixed four-row
//! order (`metadata`, `plannedWorkouts`, `templateLibrary`, `rideUpload`). No
//! adapter type appears here — the store is a port.

use sb_ports::{SyncDestination, SyncSwitchKind, SyncSwitches, SyncSwitchesPort};

use crate::error::AppError;

/// The four sync switches of a destination as a stored setting.
pub struct SyncSettings<'a> {
    port: &'a mut dyn SyncSwitchesPort,
}

impl<'a> SyncSettings<'a> {
    pub fn new(port: &'a mut dyn SyncSwitchesPort) -> Self {
        Self { port }
    }

    /// Read the destination's four switches (typed destination).
    pub fn switches(&self, destination: SyncDestination) -> Result<SyncSwitches, AppError> {
        Ok(self.port.sync_switches(destination)?)
    }

    /// Read the destination's four switches from the contract word
    /// (`intervals`). An unknown destination word is a loud, permanent
    /// [`PortError::Store`].
    pub fn sync_switches(&self, destination: &str) -> Result<SyncSwitches, AppError> {
        let destination = SyncDestination::from_word(destination)?;
        self.switches(destination)
    }

    /// Write one switch (typed destination and kind) and return the stored
    /// record after commit; the other three switches keep their value.
    pub fn set_switch(
        &mut self,
        destination: SyncDestination,
        kind: SyncSwitchKind,
        enabled: bool,
    ) -> Result<SyncSwitches, AppError> {
        Ok(self.port.set_sync_switch(destination, kind, enabled)?)
    }

    /// Write one switch from the contract words (`intervals`, `metadata` /
    /// `plannedWorkouts` / `templateLibrary` / `rideUpload`) and return the
    /// stored record after commit. An unknown destination or switch word is a
    /// loud, permanent [`PortError::Store`] and changes nothing.
    pub fn set_sync_switch(
        &mut self,
        destination: &str,
        kind: &str,
        enabled: bool,
    ) -> Result<SyncSwitches, AppError> {
        let destination = SyncDestination::from_word(destination)?;
        let kind = SyncSwitchKind::from_word(kind)?;
        self.set_switch(destination, kind, enabled)
    }
}
