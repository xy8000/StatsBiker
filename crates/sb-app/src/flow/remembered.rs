//! The remembered-device start reconnect at rest (DEV-11, DEV-13, BE-17): the
//! start reconnect decision and record halves, the at-rest retry ladder and
//! the stored identity's address adoption.
//!
//! Requirement ids in this module: BE-14, BE-17, BE-46, DEV-07, DEV-11,
//! DEV-13, DEV-14

use super::*;

impl SessionHost {
    /// Reconnect one remembered device before the first tap (DEV-11, BE-17):
    /// connect by the remembered id without a scan. The device is listed from
    /// the start with the name and role it last had: when it does not answer
    /// the entry stays in the registry as `lost` so the home and pre-ride
    /// lines name it; when it does it returns `ready` with its remembered role
    /// restored (unless the device no longer reports the capability that role
    /// names). The remembered control trainer sets the host's control
    /// capabilities and re-requests control, exactly like [`Self::pair`].
    pub fn reconnect_remembered(
        &mut self,
        ports: &mut SessionPorts<'_>,
        device: &RememberedDevice,
    ) -> Result<DeviceEntry, AppError> {
        let at_epoch_ms = ports.clock.epoch_millis() as i64;
        self.begin_reconnect_remembered(device, at_epoch_ms);
        let connect = ports
            .trainer
            .connect_remembered(&remembered_identity(device));
        let control = match &connect {
            Ok(answered) if device.role == DeviceRole::Control && answered.capabilities.control => {
                Some(ports.trainer.request_control())
            }
            _ => None,
        };
        self.complete_reconnect_remembered(device, connect, control, at_epoch_ms, ports)
    }

    /// The decision half of the remembered-device start reconnect (#281): the
    /// device is listed from the first frame as `connecting` with its
    /// remembered name and role; **no device call** is made here. The shell
    /// runs the connect on its device lane after the shell is built and hands
    /// the outcome to [`Self::complete_reconnect_remembered`].
    pub fn begin_reconnect_remembered(&mut self, device: &RememberedDevice, at_epoch_ms: i64) {
        if self.devices.get(&device.id).is_none() {
            // No scan ran before the reconnect: the remembered role names the
            // kind and the signal is unknown until a scan reports one (BE-46).
            let kind = DeviceRegistry::kind_for_role(device.role);
            self.devices.register(
                device.id.clone(),
                device.name.clone(),
                device.role,
                kind,
                None,
            );
        }
        // A remembered device paired and worked before (#286).
        if !self.worked_before.contains(&device.id) {
            self.worked_before.push(device.id.clone());
        }
        if !self.remembered_open.contains(&device.id) {
            self.remembered_open.push(device.id.clone());
        }
        if self.devices.get(&device.id).map(|entry| entry.state) == Some(DeviceState::Idle) {
            let _ = self
                .devices
                .transition(&device.id, DeviceState::Connecting, at_epoch_ms);
        }
    }

    /// The remembered devices whose next at-rest reconnect attempt is due at
    /// `now` (monotonic ms, DEV-11 + DEV-07, device report F1). Each returned
    /// device is reserved (in flight) until its completion is reported; the
    /// shell's standing tick hands them to the device lane.
    pub fn due_remembered_retries(&mut self, now: Millis) -> Vec<RememberedDevice> {
        self.remembered_retries
            .iter_mut()
            .filter_map(|retry| {
                retry
                    .ladder
                    .begin_attempt(now)
                    .map(|_| retry.device.clone())
            })
            .collect()
    }

    /// Whether a remembered start reconnect is still pending: a device not yet
    /// connected or forgotten, or one with an active at-rest retry. Keeps the
    /// standing tick alive until every remembered device settled (F1).
    pub fn remembered_work_pending(&self) -> bool {
        !self.remembered_open.is_empty() || !self.remembered_retries.is_empty()
    }

    /// Clear the at-rest retry and the open start-reconnect bookkeeping of
    /// `device`: a successful connect or a forget ends its retries (DEV-11,
    /// device report F1).
    pub fn clear_remembered_retry(&mut self, device: &DeviceId) {
        self.remembered_retries
            .retain(|retry| &retry.device.id != device);
        self.remembered_open.retain(|open| open != device);
    }

    /// Arm or advance the at-rest retry of one remembered device (DEV-11,
    /// DEV-07): the first failure starts the ladder (first retry 1 s later),
    /// every further failed attempt takes the next backoff step of the ladder
    /// (2, 4, 8 s and the 15 s cap).
    fn remembered_retry_failed(&mut self, device: &RememberedDevice, at: Millis) {
        if !self.remembered_open.contains(&device.id) {
            self.remembered_open.push(device.id.clone());
        }
        if let Some(retry) = self
            .remembered_retries
            .iter_mut()
            .find(|retry| retry.device.id == device.id)
        {
            retry.device = device.clone();
            retry.ladder.failed(at);
        } else {
            let mut ladder = ReconnectLadder::new();
            ladder.start(at);
            self.remembered_retries.push(RememberedRetry {
                device: device.clone(),
                ladder,
            });
        }
    }

    /// The record half of the remembered-device start reconnect (#281/#282):
    /// applies the connect and optional control-request outcome the device
    /// lane observed — registry transitions, role fallback, control
    /// capabilities, the contention note (#286), the source-change record and
    /// the stored identity.
    ///
    /// DEV-11, DEV-13 (report F5): a remembered device that answers under a
    /// changed platform address is adopted — the registry entry, the stored
    /// remembered row and the stored source priority take the id it answered
    /// under, so the next start reconnects the new address instead of asking
    /// for the stale one until the device is forgotten.
    pub fn complete_reconnect_remembered(
        &mut self,
        device: &RememberedDevice,
        connect: Result<RememberedConnect, PortError>,
        control: Option<Result<(), PortError>>,
        at_epoch_ms: i64,
        ports: &mut SessionPorts<'_>,
    ) -> Result<DeviceEntry, AppError> {
        let before = self.resolved_sources();
        match connect {
            Ok(answered) => {
                let RememberedConnect {
                    id: answered_id,
                    capabilities,
                } = answered;
                let device = if answered_id == device.id {
                    device.clone()
                } else {
                    let adopted = RememberedDevice {
                        id: answered_id.clone(),
                        name: device.name.clone(),
                        role: device.role,
                    };
                    self.adopt_device_address(&device.id, &answered_id);
                    self.persist_remembered_address(&adopted, &device.id, ports)?;
                    adopted
                };
                // A successful connect clears the at-rest retry and settles
                // the open start reconnect of this device (DEV-11, F1).
                self.clear_remembered_retry(&device.id);
                let mut entry = self
                    .devices
                    .connected(&device.id, &device.name, &capabilities, at_epoch_ms)?
                    .clone();
                // The remembered role comes back unless the device no longer
                // reports the capability it names; then the derived
                // measurement role is the closest honest answer.
                let fallback = entry
                    .role
                    .metric()
                    .filter(|metric| !entry.supplies(*metric))
                    .and_then(|_| DeviceRegistry::measurement_role(&capabilities))
                    .filter(|fallback| *fallback != entry.role);
                if let Some(role) = fallback {
                    entry = self.devices.assign_role(&device.id, role)?.clone();
                }
                if entry.role == DeviceRole::Control {
                    self.set_trainer_capabilities(&capabilities);
                    if capabilities.control && matches!(control, Some(Err(_))) {
                        // The link answered but not the control request:
                        // degraded, not lost (BE-14). Startup continues and
                        // the device line says it is not ready.
                        let _ =
                            self.devices
                                .transition(&device.id, DeviceState::Degraded, at_epoch_ms);
                    }
                }
                self.note_connect_success(&device.id);
                let entry = self.devices.get(&device.id).cloned().unwrap_or(entry);
                // DEV-11: the stored row carries the role the device holds
                // now (a role that fell back or was assigned is remembered).
                let remembered =
                    RememberedDevice::new(entry.id.clone(), entry.name.clone(), entry.role);
                DeviceMemory::new(&mut *ports.log).remember_device(&remembered)?;
                self.record_source_changes(ports, &before)?;
                Ok(entry)
            }
            Err(error) => {
                self.note_connect_failure(&device.id, &error);
                if self.devices.get(&device.id).map(|entry| entry.state) == Some(DeviceState::Idle)
                {
                    let _ =
                        self.devices
                            .transition(&device.id, DeviceState::Connecting, at_epoch_ms);
                }
                let _ = self
                    .devices
                    .transition(&device.id, DeviceState::Lost, at_epoch_ms);
                if error.failure_reason() == Some(sb_domain::DeviceFailure::OutOfSlots) {
                    // DEV-14 (F4): a full adapter is not retried — a second
                    // attempt cannot clear the limit. The device stays `lost`,
                    // the at-rest ladder is cleared and the operator frees a
                    // link and connects again.
                    self.clear_remembered_retry(&device.id);
                    return Err(AppError::Port(error));
                }
                // DEV-11 + DEV-07 (device report F1): a remembered device that
                // does not answer keeps the retried state and its own at-rest
                // backoff ladder (1, 2, 4, 8 s, capped at 15 s) until it
                // answers or is forgotten.
                let at = Millis::from_millis(ports.clock.monotonic_millis() as i64);
                self.remembered_retry_failed(device, at);
                let _ = self
                    .devices
                    .transition(&device.id, DeviceState::Reconnecting, at_epoch_ms);
                Err(AppError::Port(error))
            }
        }
    }

    /// DEV-11, DEV-13 (report F5): a remembered device answered under a new
    /// platform address — every piece of host bookkeeping keyed by its old id
    /// follows it: the registry entry keeps its name, role, state,
    /// capabilities and signal and takes the new id, and the worked-before
    /// record, failure counter, open start reconnect, at-rest retry and gear
    /// model follow the device.
    fn adopt_device_address(&mut self, old: &DeviceId, new: &DeviceId) {
        self.devices.adopt_address(old, new);
        for id in &mut self.worked_before {
            if id == old {
                *id = new.clone();
            }
        }
        for id in &mut self.remembered_open {
            if id == old {
                *id = new.clone();
            }
        }
        for (id, _) in &mut self.connect_failures {
            if id == old {
                *id = new.clone();
            }
        }
        for retry in &mut self.remembered_retries {
            if &retry.device.id == old {
                retry.device.id = new.clone();
            }
        }
        if self.gear_watts_device.as_ref() == Some(old) {
            self.gear_watts_device = Some(new.clone());
        }
    }

    /// DEV-11, DEV-13 (report F5): the stored identity follows the address the
    /// device answered under — the remembered row takes the new id (with its
    /// name and role), the stale row of the old address is removed, and the
    /// stored per-metric source priority replaces the old id in place.
    fn persist_remembered_address(
        &mut self,
        device: &RememberedDevice,
        old_id: &DeviceId,
        ports: &mut SessionPorts<'_>,
    ) -> Result<(), AppError> {
        {
            let mut memory = DeviceMemory::new(&mut *ports.log);
            memory.remember_device(device)?;
        }
        ports.log.forget_device(old_id)?;
        let priority = {
            let mut settings = crate::settings::Settings::new(&mut *ports.log);
            settings.rename_device(old_id, &device.id)?
        };
        self.apply_source_priority(priority);
        Ok(())
    }

    /// Reconcile the at-rest registry with the port's live links (DEV-11,
    /// DEV-13, report F5): a remembered device that dropped while no ride
    /// runs — a sensor strap taken off, a trainer gone — moves from
    /// `ready`/`degraded` to `lost` and is armed on the DEV-07 at-rest retry
    /// ladder (1, 2, 4, 8 s, capped at 15 s) instead of reading `ready` until
    /// the next device read. A device the adapter refused for its connection
    /// limit (DEV-14) and a device that never worked are not armed. Called by
    /// the shell's standing tick while no ride runs.
    pub fn reconcile_at_rest(
        &mut self,
        ports: &mut SessionPorts<'_>,
        now: Millis,
        at_epoch_ms: i64,
    ) {
        self.sync_control_state(ports.trainer.state(), at_epoch_ms);
        self.sync_linked_devices(&mut *ports.trainer, at_epoch_ms);
        let lost: Vec<DeviceEntry> = self
            .devices
            .entries()
            .iter()
            .filter(|entry| entry.state == DeviceState::Lost)
            .cloned()
            .collect();
        for entry in lost {
            if !self.worked_before.contains(&entry.id) || entry.connection_limit.is_some() {
                continue;
            }
            if self
                .remembered_retries
                .iter()
                .any(|retry| retry.device.id == entry.id)
            {
                continue;
            }
            let device = RememberedDevice {
                id: entry.id.clone(),
                name: entry.name.clone(),
                role: entry.role,
            };
            self.remembered_retry_failed(&device, now);
            let _ = self
                .devices
                .transition(&entry.id, DeviceState::Reconnecting, at_epoch_ms);
        }
    }
}
