//! The remembered-devices port (DEV-11, BE-17).
//!
//! A paired device is remembered across restarts with the role assignment
//! that last succeeded, so the app can reconnect it at start before the first
//! tap: the devices are `ready`, not `scanning` (§8.6, PLT-15). The store
//! keeps the list; the use case decides when a connection or a role
//! assignment is worth remembering.

use sb_domain::{DeviceId, DeviceRole};

use crate::error::PortError;

/// One device remembered across restarts (DEV-11): its id, the display name
/// it last advertised and the role assignment that last succeeded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RememberedDevice {
    pub id: DeviceId,
    /// The display name the platform advertised; shown when the device is
    /// missing, not only when it reconnects.
    pub name: String,
    /// The last successful DEV-04 role assignment (`control` or a metric
    /// role). Restored on reconnect when the device still supports it.
    pub role: DeviceRole,
}

impl RememberedDevice {
    pub fn new(id: DeviceId, name: impl Into<String>, role: DeviceRole) -> Self {
        Self {
            id,
            name: name.into(),
            role,
        }
    }
}

/// The store of remembered devices (DEV-11, BE-17).
///
/// One [`RememberedDevicesPort::remember_device`] call is one durable
/// transaction (NFR-33): it returns only after commit, and a refused write
/// changes nothing.
pub trait RememberedDevicesPort {
    /// Every remembered device in first-remembered order. A fresh store has
    /// no remembered device (an empty list); a corrupt row is a loud
    /// [`PortError::Store`], never a silent default (PLT-09).
    fn load_remembered_devices(&self) -> Result<Vec<RememberedDevice>, PortError>;

    /// Insert or update one remembered device in one transaction and return
    /// only after commit (NFR-33). An existing id updates its name and role in
    /// place and keeps its order position; a new id is appended. An empty
    /// device id or name is refused and changes nothing.
    fn remember_device(&mut self, device: &RememberedDevice) -> Result<(), PortError>;

    /// Remove one remembered device in one transaction and return only after
    /// commit (DEV-11, BE-49, NFR-33). The other rows keep their
    /// first-remembered order. Forgetting an id the store does not hold is a
    /// no-op (`Ok(())`), so a second forget of the same device changes nothing.
    fn forget_device(&mut self, id: &DeviceId) -> Result<(), PortError>;
}
