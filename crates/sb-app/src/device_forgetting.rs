//! The forget-a-paired-device use case (BE-49, DEV-11, DEV-04, DEV-05).
//!
//! Forgetting a device is the one path that removes a device for good: the
//! connected device is disconnected through the port first, then its entry
//! leaves the registry through the state machine's `closed` path, its id is
//! stripped from every metric's `SourcePriority` (stored through
//! [`SettingsPort`]) and its remembered row is deleted. A running ride keeps
//! its id, its clock and its record: forgetting a device never ends a ride.
//!
//! An id neither in the registry nor in the remembered store is
//! [`AppError::UnknownDevice`] and changes nothing — no port call, no store
//! write.

use sb_domain::{DeviceId, DeviceRole};
use sb_ports::{ClockPort, RememberedDevicesPort, RideLogPort, SettingsPort, TrainerPort};

use crate::devices::DeviceEntry;
use crate::error::AppError;
use crate::flow::SessionHost;
use crate::settings::Settings;

impl SessionHost {
    /// Forget a paired device (BE-49, DEV-11, DEV-04, DEV-05).
    ///
    /// * A connected device (its entry holds a live link in the registry) is
    ///   disconnected through [`TrainerPort::disconnect_device`] **first**; a
    ///   disconnect failure returns before anything is changed. Only that
    ///   device's link is dropped: every other device — the trainer with its
    ///   `Control` role and priority, another sensor — keeps its link and its
    ///   readings (DEV-11, DEV-04).
    /// * The registry entry moves to `closed` through the DEV-05 machine (the
    ///   accepted move stays in the transition log for the connection log) and
    ///   is taken out of the registry, so the devices read no longer lists it.
    ///   Forgetting the control device clears the host's trainer capabilities
    ///   (`set_no_device`): the next ride is record-only until a new device
    ///   connects.
    /// * The id is dropped from every metric's ordered source list and each
    ///   changed metric is stored through [`SettingsPort`] (BE-16's rules are
    ///   unchanged; the remaining ids keep their order).
    /// * The remembered-devices row is deleted (idempotent).
    ///
    /// A remembered-only device (never registered in this run) takes the same
    /// store path without a registry entry or a port call. While a ride runs,
    /// a resolved source that changes is recorded as a `SourceSwitch`
    /// intervention and the `closed` transition is written to the connection
    /// log; the ride keeps its id and keeps recording.
    ///
    /// Returns the removed registry entry, `None` when the id was only
    /// remembered. An id neither registered nor remembered is
    /// [`AppError::UnknownDevice`] and changes nothing.
    pub fn forget_device<S>(
        &mut self,
        trainer: &mut dyn TrainerPort,
        store: &mut S,
        clock: &dyn ClockPort,
        device_id: &DeviceId,
    ) -> Result<Option<DeviceEntry>, AppError>
    where
        S: SettingsPort + RememberedDevicesPort + RideLogPort,
    {
        let connected = self.prepare_forget_device(store, device_id)?;
        if connected {
            trainer.disconnect_device(device_id)?;
        }
        self.complete_forget_device(store, clock, device_id)
    }

    /// The decision half of `forget_device` (review #280, A5): validates the
    /// id and answers whether the device holds a live link that the command
    /// thread must disconnect before the bookkeeping changes.
    pub fn prepare_forget_device<S>(
        &mut self,
        store: &mut S,
        device_id: &DeviceId,
    ) -> Result<bool, AppError>
    where
        S: RememberedDevicesPort,
    {
        let entry = self.devices().get(device_id).cloned();
        let remembered = store.load_remembered_devices()?;
        if entry.is_none() && !remembered.iter().any(|row| &row.id == device_id) {
            return Err(AppError::UnknownDevice(device_id.clone()));
        }
        // Only a device that holds a live link right now is disconnected: the
        // port's one `disconnect` drops every link, so a device waiting for
        // its reconnect (`reconnecting`, no link of its own) — a remembered
        // device that has not answered yet, or a lost sensor of a running ride
        // — must never tear down another device's live link (device report F1).
        Ok(entry.as_ref().is_some_and(|entry| {
            matches!(
                entry.state,
                sb_domain::DeviceState::Ready | sb_domain::DeviceState::Degraded
            )
        }))
    }

    /// The commit half of `forget_device` (review #280, A5): the registry,
    /// settings, remembered store and connection log bookkeeping after the
    /// optional disconnect.
    pub fn complete_forget_device<S>(
        &mut self,
        store: &mut S,
        clock: &dyn ClockPort,
        device_id: &DeviceId,
    ) -> Result<Option<DeviceEntry>, AppError>
    where
        S: SettingsPort + RememberedDevicesPort + RideLogPort,
    {
        let entry = self.devices().get(device_id).cloned();
        let remembered = store.load_remembered_devices()?;
        if entry.is_none() && !remembered.iter().any(|row| &row.id == device_id) {
            return Err(AppError::UnknownDevice(device_id.clone()));
        }
        let before = self.resolved_sources();
        let at_epoch_ms = clock.epoch_millis() as i64;

        let removed = match entry {
            Some(_) => {
                let removed = self.devices_mut().forget(device_id, at_epoch_ms)?;
                if removed.role == DeviceRole::Control {
                    self.set_no_device();
                }
                Some(removed)
            }
            None => None,
        };

        let priority = {
            let mut settings = Settings::new(&mut *store);
            settings.forget_device(device_id)?
        };
        self.apply_source_priority(priority);

        store.forget_device(device_id)?;
        // DEV-11 (device report F1): forgetting the device clears its at-rest
        // retry and ends the open start reconnect for it.
        self.clear_remembered_retry(device_id);

        self.record_source_changes_with(store, clock, &before)?;
        self.sync_connection_log_with(store, clock)?;
        Ok(removed)
    }
}
