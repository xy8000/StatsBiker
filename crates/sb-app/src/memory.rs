//! The remembered-devices use case (DEV-11, BE-17).
//!
//! A device that paired successfully is remembered with the role it held; a
//! later role assignment updates that record, and a refused assignment never
//! does. At app start the shell loads the list and reconnects it before the
//! first tap ([`crate::SessionHost::reconnect_remembered`]), so the remembered
//! devices are `ready` rather than `scanning` (PLT-15, §8.6).

use sb_domain::DeviceRole;
use sb_ports::{RememberedDevice, RememberedDevicesPort, RememberedIdentity};

use crate::devices::{DeviceEntry, DeviceRegistry};
use crate::error::AppError;

/// The remembered-devices use case over one [`RememberedDevicesPort`].
pub struct DeviceMemory<'a> {
    port: &'a mut dyn RememberedDevicesPort,
}

impl<'a> DeviceMemory<'a> {
    pub fn new(port: &'a mut dyn RememberedDevicesPort) -> Self {
        Self { port }
    }

    /// Every remembered device in first-paired order; a fresh store has none.
    pub fn load(&self) -> Result<Vec<RememberedDevice>, AppError> {
        Ok(self.port.load_remembered_devices()?)
    }

    /// Remember a connected device with the role it holds right now: the last
    /// successful role assignment (DEV-11). Called after a pairing, a sensor
    /// connect or an accepted role assignment, never after a refused one.
    pub fn remember(&mut self, entry: &DeviceEntry) -> Result<(), AppError> {
        self.remember_device(&RememberedDevice::new(
            entry.id.clone(),
            entry.name.clone(),
            entry.role,
        ))
    }

    /// Remember one device record as given.
    pub fn remember_device(&mut self, device: &RememberedDevice) -> Result<(), AppError> {
        self.port.remember_device(device)?;
        Ok(())
    }
}

/// The identity a remembered connect looks a device up by (DEV-11, DEV-13,
/// report F5): its stored platform id, the advertised name it was remembered
/// with and the kind its remembered role names. The adapter resolves a changed
/// transport address on name and kind, never on the old address alone.
pub fn remembered_identity(device: &RememberedDevice) -> RememberedIdentity {
    RememberedIdentity {
        id: device.id.clone(),
        name: device.name.clone(),
        kind: DeviceRegistry::kind_for_role(device.role),
    }
}

/// The order remembered devices are reconnected in at app start (DEV-11): the
/// remembered control device first — so a measurement device never claims the
/// control role before the trainer is back — then the rest in first-paired
/// order. The sort is stable, so the stored order is kept inside both groups.
pub fn reconnect_order(
    devices: impl IntoIterator<Item = RememberedDevice>,
) -> Vec<RememberedDevice> {
    let mut ordered: Vec<RememberedDevice> = devices.into_iter().collect();
    ordered.sort_by_key(|device| device.role != DeviceRole::Control);
    ordered
}
