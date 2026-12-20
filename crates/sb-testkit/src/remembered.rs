//! The remembered-devices double and the shared `RememberedDevicesPort`
//! contract.
//!
//! [`remembered_devices_port_contract`] is the suite every adapter runs
//! against its real store (the SQLite adapter calls it from
//! `tests/remembered_sqlite.rs`); the test at the bottom runs the same suite
//! against [`InMemoryRememberedDevices`], so the double and the adapter cannot
//! drift apart without failing a test.

use sb_domain::{DeviceId, DeviceRole};
use sb_ports::{PortError, RememberedDevice, RememberedDevicesPort};

/// In-memory `RememberedDevicesPort` double: the same first-remembered order,
/// in-place update semantics and validation as the SQLite adapter, with no I/O.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InMemoryRememberedDevices {
    pub devices: Vec<RememberedDevice>,
}

impl InMemoryRememberedDevices {
    pub fn new() -> Self {
        Self::default()
    }
}

impl RememberedDevicesPort for InMemoryRememberedDevices {
    fn load_remembered_devices(&self) -> Result<Vec<RememberedDevice>, PortError> {
        Ok(self.devices.clone())
    }

    fn remember_device(&mut self, device: &RememberedDevice) -> Result<(), PortError> {
        let name = device.name.trim();
        if device.id.as_str().trim().is_empty() {
            return Err(PortError::Store(
                "remembered device id must not be empty".to_string(),
            ));
        }
        if name.is_empty() {
            return Err(PortError::Store(
                "remembered device name must not be empty".to_string(),
            ));
        }
        if let Some(existing) = self.devices.iter_mut().find(|row| row.id == device.id) {
            existing.name = name.to_owned();
            existing.role = device.role;
        } else {
            self.devices
                .push(RememberedDevice::new(device.id.clone(), name, device.role));
        }
        Ok(())
    }

    fn forget_device(&mut self, id: &DeviceId) -> Result<(), PortError> {
        self.devices.retain(|row| &row.id != id);
        Ok(())
    }
}

/// The `RememberedDevicesPort` contract (DEV-11, BE-17).
///
/// `fresh` returns a new store in its fresh-install state — for the adapter,
/// a new database file; for the testkit, an empty
/// [`InMemoryRememberedDevices`]. `reopen` returns a new handle over the store
/// `fresh` last opened (the adapter reopens the same database file; the double
/// shares its state), so the BE-49 forget points can prove a forgotten device
/// does not come back across a restart. Every point runs on its own instance
/// so the checks do not depend on order.
pub fn remembered_devices_port_contract(
    mut fresh: impl FnMut() -> Box<dyn RememberedDevicesPort>,
    mut reopen: impl FnMut() -> Box<dyn RememberedDevicesPort>,
) {
    // 1. A fresh store has no remembered device.
    {
        let port = fresh();
        assert!(
            port.load_remembered_devices()
                .expect("a fresh store loads")
                .is_empty(),
            "a fresh store has no remembered device"
        );
    }

    // 2. Paired devices round-trip with their last role assignment, in
    //    first-remembered order.
    {
        let mut port = fresh();
        let kickr = RememberedDevice::new(
            DeviceId::new("ble:kickr"),
            "Wahoo Kickr",
            DeviceRole::Control,
        );
        let meter = RememberedDevice::new(
            DeviceId::new("ble:assioma"),
            "Assioma Duo",
            DeviceRole::Power,
        );
        port.remember_device(&kickr).expect("remember the trainer");
        port.remember_device(&meter).expect("remember the meter");
        let loaded = port
            .load_remembered_devices()
            .expect("reload remembered devices");
        assert_eq!(loaded, vec![kickr, meter]);
    }

    // 3. Remembering an id again updates its name and role in place and keeps
    //    its first-remembered position.
    {
        let mut port = fresh();
        let trainer = RememberedDevice::new(
            DeviceId::new("ble:kickr"),
            "Wahoo Kickr",
            DeviceRole::Control,
        );
        let strap = RememberedDevice::new(
            DeviceId::new("ble:strap"),
            "Garmin HR",
            DeviceRole::HeartRate,
        );
        port.remember_device(&trainer)
            .expect("remember the trainer");
        port.remember_device(&strap).expect("remember the strap");

        let reassigned = RememberedDevice::new(
            DeviceId::new("ble:strap"),
            "Garmin HRM-Pro",
            DeviceRole::Speed,
        );
        port.remember_device(&reassigned)
            .expect("an existing device updates in place");
        assert_eq!(
            port.load_remembered_devices().expect("reload"),
            vec![trainer, reassigned],
            "no duplicate row, the first-remembered order is kept"
        );
    }

    // 4. Every DEV-04 role word round-trips (storage names cannot drift).
    {
        let mut port = fresh();
        for (index, role) in [
            DeviceRole::Control,
            DeviceRole::Power,
            DeviceRole::Cadence,
            DeviceRole::HeartRate,
            DeviceRole::Speed,
        ]
        .into_iter()
        .enumerate()
        {
            port.remember_device(&RememberedDevice::new(
                DeviceId::new(format!("ble:device-{index}")),
                format!("Device {index}"),
                role,
            ))
            .expect("remember a role");
        }
        let roles: Vec<DeviceRole> = port
            .load_remembered_devices()
            .expect("reload")
            .into_iter()
            .map(|device| device.role)
            .collect();
        assert_eq!(
            roles,
            vec![
                DeviceRole::Control,
                DeviceRole::Power,
                DeviceRole::Cadence,
                DeviceRole::HeartRate,
                DeviceRole::Speed,
            ]
        );
    }

    // 5. An empty device id or name is refused and changes nothing.
    {
        let mut port = fresh();
        let before = RememberedDevice::new(
            DeviceId::new("ble:kickr"),
            "Wahoo Kickr",
            DeviceRole::Control,
        );
        port.remember_device(&before)
            .expect("remember a valid device");

        let empty_id = RememberedDevice::new(DeviceId::new("  "), "Ghost", DeviceRole::Power);
        let err = port
            .remember_device(&empty_id)
            .expect_err("an empty device id is refused");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());

        let empty_name = RememberedDevice::new(DeviceId::new("ble:gain"), " ", DeviceRole::Power);
        let err = port
            .remember_device(&empty_name)
            .expect_err("an empty device name is refused");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");

        assert_eq!(
            port.load_remembered_devices()
                .expect("reload after refusals"),
            vec![before],
            "a refused write changes nothing"
        );
    }

    // 6. Forgetting one device removes it and leaves the others in their
    //    first-remembered order; a second forget of the same id is a no-op.
    {
        let mut port = fresh();
        let trainer = RememberedDevice::new(
            DeviceId::new("ble:kickr"),
            "Wahoo Kickr",
            DeviceRole::Control,
        );
        let meter = RememberedDevice::new(
            DeviceId::new("ble:assioma"),
            "Assioma Duo",
            DeviceRole::Power,
        );
        let strap = RememberedDevice::new(
            DeviceId::new("ble:strap"),
            "Garmin HR",
            DeviceRole::HeartRate,
        );
        port.remember_device(&trainer)
            .expect("remember the trainer");
        port.remember_device(&meter).expect("remember the meter");
        port.remember_device(&strap).expect("remember the strap");

        port.forget_device(&meter.id)
            .expect("forget the remembered meter");
        assert_eq!(
            port.load_remembered_devices().expect("reload after forget"),
            vec![trainer.clone(), strap.clone()],
            "only the forgotten device is gone; the others keep their order"
        );

        port.forget_device(&meter.id)
            .expect("a second forget is a no-op");
        assert_eq!(
            port.load_remembered_devices()
                .expect("reload after second forget"),
            vec![trainer, strap],
            "the second forget changes nothing"
        );
    }

    // 7. A forgotten device does not come back after a reopen; the devices
    //    that were not forgotten are still there in their order.
    {
        let mut port = fresh();
        let trainer = RememberedDevice::new(
            DeviceId::new("ble:kickr"),
            "Wahoo Kickr",
            DeviceRole::Control,
        );
        let meter = RememberedDevice::new(
            DeviceId::new("ble:assioma"),
            "Assioma Duo",
            DeviceRole::Power,
        );
        port.remember_device(&trainer)
            .expect("remember the trainer");
        port.remember_device(&meter).expect("remember the meter");
        port.forget_device(&trainer.id)
            .expect("forget the remembered trainer");
        drop(port);

        let reopened = reopen();
        assert_eq!(
            reopened
                .load_remembered_devices()
                .expect("reload after reopen"),
            vec![meter],
            "the forgotten device does not come back after reopening"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// A port view over shared in-memory state, so `reopen` hands back a
    /// second handle over the same data like the SQLite adapter's file reopen.
    struct SharedRemembered(Rc<RefCell<InMemoryRememberedDevices>>);

    impl RememberedDevicesPort for SharedRemembered {
        fn load_remembered_devices(&self) -> Result<Vec<RememberedDevice>, PortError> {
            self.0.borrow().load_remembered_devices()
        }

        fn remember_device(&mut self, device: &RememberedDevice) -> Result<(), PortError> {
            self.0.borrow_mut().remember_device(device)
        }

        fn forget_device(&mut self, id: &DeviceId) -> Result<(), PortError> {
            self.0.borrow_mut().forget_device(id)
        }
    }

    #[test]
    fn in_memory_remembered_devices_pass_the_port_contract() {
        let state = Rc::new(RefCell::new(InMemoryRememberedDevices::new()));
        let fresh_state = Rc::clone(&state);
        let reopen_state = Rc::clone(&state);
        remembered_devices_port_contract(
            move || {
                *fresh_state.borrow_mut() = InMemoryRememberedDevices::new();
                Box::new(SharedRemembered(Rc::clone(&fresh_state)))
            },
            move || Box::new(SharedRemembered(Rc::clone(&reopen_state))),
        );
    }
}
