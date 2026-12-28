//! The device pairing use case (BE-48, D-BLE-4): scan the nearby devices and
//! pair the one the operator picked.
//!
//! Nothing here picks a device: `scan` lists every advertised peripheral and
//! connects nothing; `pair` connects exactly the id the operator named. A
//! manual scan therefore never auto-connects the first trainer (DEV-01,
//! DEV-02, Q-BLE-4 = a), and a sensor is never asked for FTMS control: control
//! is requested only for a trainer that reported a Control Point, never for a
//! sensor or a read-only trainer.

use std::time::Duration;

use sb_domain::{DeviceId, DeviceState};
use sb_ports::{
    Capabilities, ClockPort, DeviceKind, DiscoveredTrainer, PortError, RememberedDevicesPort,
    RideLogPort, ScanCancel, TrainerPort,
};

use crate::devices::DeviceEntry;
use crate::error::AppError;
use crate::flow::{SessionHost, SessionState};
use crate::memory::DeviceMemory;

/// One device a scan found (BE-48): its discovery data and whether it is
/// already paired — in the device registry or in the remembered-devices set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredDevice {
    /// The device id `pair` takes — the operator's explicit pick.
    pub id: DeviceId,
    /// The advertised display name (DEV-01).
    pub name: String,
    /// What the peripheral is: trainer, heart rate, cycling power or speed and
    /// cadence (BE-46).
    pub kind: DeviceKind,
    /// Whether the peripheral advertises FTMS control; a sensor is never
    /// controllable.
    pub controllable: bool,
    /// Already in the device registry or remembered across restarts (BE-48):
    /// the nearby list renders it as paired and offers no second pair.
    pub paired: bool,
    /// Already paired **and** connected right now (HR-Tracker #236, B2): the
    /// registry entry is in `ready` or `degraded`. A remembered strap that is
    /// asleep or simply not connected reads `paired: true, ready: false` and
    /// the Pair surface offers `Connect` instead of an inert `Paired`.
    pub ready: bool,
}

/// The `DiscoveredTrainer` records a scan answered: the pairing use case turns
/// them into [`DiscoveredDevice`] with the paired and ready state resolved.
fn discovered_device(device: DiscoveredTrainer, paired: bool, ready: bool) -> DiscoveredDevice {
    DiscoveredDevice {
        id: device.id,
        name: device.name,
        kind: device.kind,
        controllable: device.controllable,
        paired,
        ready,
    }
}

impl SessionHost {
    /// Scan for `timeout` and answer every advertised peripheral with its kind
    /// and whether it is already paired (BE-48, DEV-01, DEV-02, DEV-11).
    ///
    /// The scan wraps `TrainerPort::scan` and connects nothing: no device entry
    /// is created, no state moves and nothing is picked automatically
    /// (D-BLE-4). A scan that finds nothing answers an empty list, never an
    /// error. `paired` is resolved from the device registry and the
    /// remembered-devices set the store holds.
    pub fn scan_devices<S>(
        &mut self,
        trainer: &mut dyn TrainerPort,
        store: &mut S,
        timeout: Duration,
    ) -> Result<Vec<DiscoveredDevice>, AppError>
    where
        S: RememberedDevicesPort,
    {
        self.scan_devices_cancellable(trainer, store, timeout, ScanCancel::new())
    }

    /// [`SessionHost::scan_devices`] with a cancel handle (ISSUE-235): `Stop
    /// scan` cancels the in-flight window and the use case answers the devices
    /// that advertised so far — a short scan, not an error.
    pub fn scan_devices_cancellable<S>(
        &mut self,
        trainer: &mut dyn TrainerPort,
        store: &mut S,
        timeout: Duration,
        cancel: ScanCancel,
    ) -> Result<Vec<DiscoveredDevice>, AppError>
    where
        S: RememberedDevicesPort,
    {
        let found = trainer
            .scan_cancellable(timeout, cancel)
            .map_err(AppError::Port)?;
        self.apply_scan_result(store, found)
    }

    /// Record a finished scan window's answer (BE-48, DEV-01, DEV-02): every
    /// discovered peripheral enters the device registry and is projected with
    /// its `paired` and `ready` state. Split from the wait so a shell can drop
    /// its lock while the radio waits the window out (ISSUE-247).
    pub fn apply_scan_result<S>(
        &mut self,
        store: &mut S,
        found: Vec<DiscoveredTrainer>,
    ) -> Result<Vec<DiscoveredDevice>, AppError>
    where
        S: RememberedDevicesPort,
    {
        let remembered = store.load_remembered_devices()?;
        self.devices_mut().observe_discovery(&found);
        Ok(found
            .into_iter()
            .map(|device| {
                let entry = self.devices().get(&device.id);
                let paired = entry.is_some() || remembered.iter().any(|row| row.id == device.id);
                let ready = entry.is_some_and(|entry| {
                    matches!(entry.state, DeviceState::Ready | DeviceState::Degraded)
                });
                discovered_device(device, paired, ready)
            })
            .collect())
    }

    /// Pair the device the operator named (BE-48, DEV-01, DEV-02, DEV-11).
    ///
    /// Connects **the named device** through the `add_device` path, requests
    /// FTMS control only for a trainer with a Control Point (never for a
    /// sensor and never for a read-only trainer), reads the capabilities the
    /// connect answered with, registers the device with its kind and signal,
    /// and remembers it with the role it holds. Nothing is picked
    /// automatically; an unknown id is the port's error.
    pub fn pair_device<S>(
        &mut self,
        trainer: &mut dyn TrainerPort,
        store: &mut S,
        clock: &dyn ClockPort,
        device_id: &DeviceId,
    ) -> Result<DeviceEntry, AppError>
    where
        S: RideLogPort + RememberedDevicesPort,
    {
        let connected = trainer.connect(device_id);
        let entry = self.complete_add_device(store, clock, device_id, connected)?;
        let control = if entry.kind == DeviceKind::Trainer && entry.capabilities.control {
            trainer.request_control()
        } else {
            Ok(())
        };
        self.complete_pair_control(store, clock, device_id, control)?;
        Ok(self.devices().get(device_id).cloned().unwrap_or(entry))
    }

    /// The commit half of `connect` for the pairing/add-device path (review
    /// #280, A5): the command thread performed `connect`, this records the
    /// registry transitions, source changes and the connection log.
    pub fn complete_add_device<S>(
        &mut self,
        store: &mut S,
        clock: &dyn ClockPort,
        device_id: &DeviceId,
        result: Result<Capabilities, PortError>,
    ) -> Result<DeviceEntry, AppError>
    where
        S: RideLogPort,
    {
        let before = self.resolved_sources();
        let at_epoch_ms = clock.epoch_millis() as i64;
        let name = self
            .devices()
            .get(device_id)
            .map(|entry| entry.name.clone())
            .or_else(|| self.devices().advertised_name(device_id).map(str::to_owned))
            .unwrap_or_else(|| device_id.as_str().to_owned());
        let result = match result {
            Ok(capabilities) => {
                let entry = self
                    .devices_mut()
                    .connected(device_id, &name, &capabilities, at_epoch_ms)?
                    .clone();
                // A successful connect clears a pending at-rest retry of the
                // same device (DEV-11, device report F1).
                self.clear_remembered_retry(device_id);
                self.record_source_changes_with(store, clock, &before)?;
                Ok(entry)
            }
            Err(error) => {
                // DEV-14 (F4): a limit refusal names the adapter limit on the
                // device line; a pair failure writes no contention note.
                self.note_connection_limit(device_id, &error);
                if let Some(state) = self.devices().get(device_id).map(|entry| entry.state) {
                    if matches!(state, DeviceState::Idle | DeviceState::Scanning) {
                        let _ = self.devices_mut().transition(
                            device_id,
                            DeviceState::Connecting,
                            at_epoch_ms,
                        );
                    }
                    let _ =
                        self.devices_mut()
                            .transition(device_id, DeviceState::Lost, at_epoch_ms);
                }
                Err(AppError::Port(error))
            }
        };
        if self.state() == SessionState::Running {
            let synced = self.sync_connection_log_with(store, clock);
            if result.is_ok() {
                synced?;
            }
        }
        result
    }

    /// The commit half of the pairing's control request and memory (review
    /// #280, A5): registers the trainer capabilities, degrades on a refused
    /// control request and remembers the device with the role it holds.
    pub fn complete_pair_control<S>(
        &mut self,
        store: &mut S,
        clock: &dyn ClockPort,
        device_id: &DeviceId,
        control: Result<(), PortError>,
    ) -> Result<DeviceEntry, AppError>
    where
        S: RememberedDevicesPort,
    {
        if let Err(error) = control {
            // The link answered the connect but not the control request: the
            // device is degraded, not paired ready.
            let at_epoch_ms = clock.epoch_millis() as i64;
            let _ = self
                .devices_mut()
                .transition(device_id, DeviceState::Degraded, at_epoch_ms);
            return Err(AppError::Port(error));
        }
        let Some(entry) = self.devices().get(device_id).cloned() else {
            return Err(AppError::UnknownDevice(device_id.clone()));
        };
        if entry.kind == DeviceKind::Trainer {
            // A read-only trainer (no Control Point) still records: the host
            // learns its capabilities so a ride starts without a setpoint
            // write (DEV-01). A sensor never changes the trainer capability.
            self.set_trainer_capabilities(&entry.capabilities);
        }
        // DEV-11: the device is remembered with the role it holds right now.
        let mut memory = DeviceMemory::new(store);
        memory.remember(&entry)?;
        Ok(self.devices().get(device_id).cloned().unwrap_or(entry))
    }
}
