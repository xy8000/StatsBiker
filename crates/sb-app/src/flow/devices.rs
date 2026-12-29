//! The device registry: the capabilities of the connected trainer (DEV-01),
//! pairing and adding devices (DEV-02, DEV-05, BE-15), the per-metric source
//! priority (DEV-04, BE-16), the DEV-04 role assignment and the connect notes
//! (contention, connection limit, DEV-14).
//!
//! Requirement ids in this module: ADR-0009, BE-14, BE-15, BE-16, BE-18,
//! BE-48, BE-49, DATA-05, DATA-14, DEV-01, DEV-02, DEV-04, DEV-05, DEV-06,
//! DEV-07, DEV-11, DEV-14, LIVE-12, PLT-15

use super::*;

/// Adopt the capabilities a connected trainer reported (DEV-01, BE-14): a
/// read-only trainer (`control == false`) records the ride without a setpoint
/// write and refuses control writes with its labelled reason; simulation and
/// resistance support follow the same report. Shared by the connect path, the
/// blocking reconnect and the device lane's reconnect completion.
pub(super) fn adopt_trainer_capabilities(
    control_writes: &mut ControlWrites,
    simulation_supported: &mut bool,
    resistance_supported: &mut bool,
    capabilities: &Capabilities,
) {
    *control_writes = if capabilities.control {
        ControlWrites::Writable
    } else {
        ControlWrites::ReadOnly(
            capabilities
                .read_only_reason()
                .unwrap_or(READ_ONLY_TRAINER_REASON),
        )
    };
    *simulation_supported = capabilities.simulation;
    *resistance_supported = capabilities.resistance;
}

/// How many consecutive connect failures of a previously working device
/// raise the "not answering — another program may be using it" note (#286).
pub(super) const CONTENTION_FAILURES: u32 = 3;

/// Field-level helper of [`SessionHost::note_connect_success`]: usable while
/// another field of the host is borrowed (the running ride).
pub(super) fn note_connect_success_in(
    devices: &mut DeviceRegistry,
    failures: &mut Vec<(DeviceId, u32)>,
    worked_before: &mut Vec<DeviceId>,
    device: &DeviceId,
) {
    failures.retain(|(id, _)| id != device);
    if !worked_before.contains(device) {
        worked_before.push(device.clone());
    }
    devices.set_contention(device, None);
    // A link the adapter took clears the connection-limit sentence (DEV-14).
    devices.set_connection_limit(device, None);
}

/// Record the adapter's connection limit on the device line when `error` is a
/// limit refusal (DEV-14, device report F4): the links observed right now —
/// the ready devices other than this one — and the maximum the stack named,
/// when it named one. Answers whether `error` was a limit refusal.
///
/// A limit refusal never raises or counts a contention note: the limit is the
/// adapter's, never another program's, so a stale contention suspicion on the
/// same line is cleared.
pub(super) fn note_connection_limit_in(
    devices: &mut DeviceRegistry,
    device: &DeviceId,
    error: &PortError,
) -> bool {
    if error.failure_reason() != Some(sb_domain::DeviceFailure::OutOfSlots) {
        return false;
    }
    let observed = devices
        .entries()
        .iter()
        .filter(|entry| &entry.id != device && entry.state == DeviceState::Ready)
        .count() as u32;
    let max = error
        .diagnostic_detail()
        .and_then(sb_domain::ConnectionLimit::max_named_in);
    devices.set_connection_limit(device, Some(sb_domain::ConnectionLimit::new(observed, max)));
    devices.set_contention(device, None);
    true
}

/// Field-level helper of [`SessionHost::note_connect_failure`].
pub(super) fn note_connect_failure_in(
    devices: &mut DeviceRegistry,
    failures: &mut Vec<(DeviceId, u32)>,
    worked_before: &[DeviceId],
    device: &DeviceId,
    error: &PortError,
) {
    // DEV-14 (F4): an adapter out of connection slots is no contention with
    // another program and no "not answering" count.
    if note_connection_limit_in(devices, device, error) {
        return;
    }
    if error.is_contention() {
        devices.set_contention(device, Some(BleContention::Busy));
        return;
    }
    let count = match failures.iter_mut().find(|(id, _)| id == device) {
        Some((_, count)) => {
            *count += 1;
            *count
        }
        None => {
            failures.push((device.clone(), 1));
            1
        }
    };
    if count >= CONTENTION_FAILURES && worked_before.contains(device) {
        devices.set_contention(device, Some(BleContention::NoAnswer));
    }
}

impl SessionHost {
    /// Start with no device connected (DEV-05): `GO` opens a record-only ride
    /// and records without a setpoint write. The shell starts this way until a
    /// device has connected — a ride may start with no device at all if that
    /// is all there is.
    pub fn with_no_device(mut self) -> Self {
        self.set_no_device();
        self
    }

    /// See [`Self::with_no_device`], for a host a shell already holds.
    pub fn set_no_device(&mut self) {
        self.control_writes = ControlWrites::NoDevice;
    }

    /// Apply the capabilities the trainer reported at connect (DEV-01,
    /// BE-14): a read-only trainer (`control == false`) records the ride
    /// without a setpoint write and refuses control writes with its labelled
    /// reason.
    pub fn with_trainer_capabilities(mut self, capabilities: &Capabilities) -> Self {
        self.set_trainer_capabilities(capabilities);
        self
    }

    /// See [`Self::with_trainer_capabilities`], for a host already held by a
    /// shell that pairs after construction.
    pub fn set_trainer_capabilities(&mut self, capabilities: &Capabilities) {
        adopt_trainer_capabilities(
            &mut self.control_writes,
            &mut self.simulation_supported,
            &mut self.resistance_supported,
            capabilities,
        );
    }

    /// Whether the paired trainer accepts control writes (DEV-01).
    pub fn trainer_control(&self) -> bool {
        self.control_writes.accepts_writes()
    }

    /// The labelled reason control writes are refused with, when they are
    /// (DEV-01 read-only trainer, or DEV-05 no device connected).
    pub fn read_only_reason(&self) -> Option<&'static str> {
        self.control_writes.read_only_reason()
    }

    /// Every device the registry holds, one entry each (DEV-05, BE-15).
    pub fn devices(&self) -> &DeviceRegistry {
        &self.devices
    }

    /// Mutable access to the registry for the device pairing use case (BE-48),
    /// which records what a scan advertised and moves the named device through
    /// the same DEV-05 machine.
    pub(crate) fn devices_mut(&mut self) -> &mut DeviceRegistry {
        &mut self.devices
    }

    /// Carry a device registry into the host: a shell that rebuilds its host
    /// after a finish keeps the devices it paired (BE-15).
    pub fn with_devices(mut self, devices: DeviceRegistry) -> Self {
        self.devices = devices;
        self
    }

    /// The operator's per-metric source priority in force (DEV-04, BE-16).
    pub fn source_priority(&self) -> &SourcePriority {
        &self.settings.source_priority
    }

    /// Carry a stored per-metric source priority into the host (DEV-04,
    /// BE-16), e.g. when the shell rebuilds it after a settings write.
    pub fn with_source_priority(mut self, priority: SourcePriority) -> Self {
        self.settings.source_priority = priority;
        self
    }

    /// Replace the host's in-memory per-metric source priority without
    /// recording a switch: the forget use case (DEV-11, BE-49) has already
    /// stored the stripped priority and records its own source change.
    pub(crate) fn apply_source_priority(&mut self, priority: SourcePriority) {
        self.settings.source_priority = priority;
    }

    /// The resolved source of every metric right now (DEV-04, BE-16): the
    /// highest-priority ready device that measures each metric, else the
    /// first ready source in registration order.
    pub fn resolved_sources(&self) -> ResolvedSources {
        ResolvedSources::resolve(&self.devices, &self.settings.source_priority)
    }

    /// The resolved source device of one metric, `None` when no ready device
    /// measures it (DEV-04, BE-16). Speed is resolved too; no v0.1 screen
    /// shows a speed value (ADR-0009).
    pub fn resolved_source(&self, metric: Metric) -> Option<DeviceId> {
        self.resolved_sources().get(metric).cloned()
    }

    /// The device whose own power measurement the ERG loop regulates on
    /// (DEV-04, BE-16): the control device while it is ready and measures
    /// power. With no Power Match an external meter never replaces this.
    pub fn erg_regulates_on(&self) -> Option<DeviceId> {
        self.devices
            .control_entry()
            .filter(|entry| entry.ready() && entry.supplies(Metric::Power))
            .map(|entry| entry.id.clone())
    }

    /// The device surface's live readings right now (Issue #238, E2, E5, E6):
    /// the newest value per device and per value type from the readings cache,
    /// the five value types for the metrics the registry resolved, and the
    /// target in force while a ride runs — pure over the owned state, the
    /// monotonic clock is passed in.
    ///
    /// Age and staleness are measured against the **monotonic** clock, never
    /// the ride time: a ride time freezes in the pause (LIVE-12) while a
    /// silent sensor on the device surface still has to read stale after
    /// two seconds (E2).
    pub fn device_readings(&self, clock: &dyn ClockPort) -> DeviceReadings {
        let now_ms = i64::try_from(clock.monotonic_millis()).unwrap_or(i64::MAX);
        let resolved = self.resolved_sources();
        let erg_regulates_on = self.erg_regulates_on();
        let target = self.target_reading();
        device_readings(
            &self.readings,
            now_ms,
            STALE_AFTER_MS,
            &self.devices,
            &resolved,
            erg_regulates_on.as_ref(),
            target.as_ref(),
        )
    }

    /// The target in force while a ride runs (Issue #238, E5): the **written**
    /// ERG target in watts — in the pause the 20 % the trainer really holds
    /// (LIVE-12), never the plan value — or the manual SIM resistance in
    /// percent, with the control device it is written to. `None` without a
    /// ride, in a mode that writes no target, or with no control device.
    fn target_reading(&self) -> Option<TargetReading> {
        let running = self.running.as_ref()?;
        let device_id = self.devices.control_entry()?.id.clone();
        match running.ride.mode() {
            ControlMode::Erg => running.last_written.map(|watts| TargetReading {
                value: watts.value(),
                mode: TargetMode::Erg,
                device_id,
            }),
            ControlMode::Sim => running.sim_gear.level().map(|gear| TargetReading {
                value: u16::from(gear.value()),
                mode: TargetMode::Sim,
                device_id,
            }),
        }
    }

    /// The ride header's device list and role assignment (DEV-04, DATA-14):
    /// every registry entry with its name and the roles it holds, in
    /// registration order. Written once into the header at `GO`.
    pub(super) fn ride_devices(&self) -> Vec<RideDevice> {
        self.devices
            .entries()
            .iter()
            .map(|entry| RideDevice::new(entry.id.clone(), entry.name.clone(), entry.roles()))
            .collect()
    }

    /// Record one DEV-04 source-switch / DATA-05 failover intervention for
    /// every metric whose resolved source changed while a ride runs. A metric
    /// that had no resolved source before the change writes no marker (adding
    /// a second source beside the existing one is not a failover); a source
    /// replaced by another — by reordering the priority or because the source
    /// dropped and a fallback took over — does.
    pub(super) fn record_source_changes(
        &mut self,
        ports: &mut SessionPorts<'_>,
        before: &ResolvedSources,
    ) -> Result<(), AppError> {
        self.record_source_changes_with(ports.log, ports.clock, before)
    }

    /// See [`Self::record_source_changes`], over the log and clock ports
    /// directly so a use case that holds no [`SessionPorts`] bundle (the
    /// device pairing of BE-48, the forget use case of BE-49) records the
    /// same intervention.
    pub(crate) fn record_source_changes_with(
        &mut self,
        log: &mut dyn RideLogPort,
        clock: &dyn ClockPort,
        before: &ResolvedSources,
    ) -> Result<(), AppError> {
        if self.state != SessionState::Running {
            return Ok(());
        }
        let after = ResolvedSources::resolve(&self.devices, &self.settings.source_priority);
        let Some(running) = self.running.as_mut() else {
            return Ok(());
        };
        for metric in Metric::ALL {
            let from = before.get(metric);
            let to = after.get(metric);
            // A failover is a move to another resolved source. A source that
            // simply went away (reconnecting or lost, no fallback ready) is a
            // gap, not a source switch: recording `to: None` would hide every
            // later sample of that source from the export timeline.
            if let (Some(from), Some(to)) = (from, to)
                && from != to
            {
                let at = running.ride.ride_time(clock);
                running.record_intervention(
                    log,
                    at,
                    InterventionKind::SourceSwitch {
                        metric,
                        from: Some(from.clone()),
                        to: Some(to.clone()),
                    },
                )?;
            }
        }
        Ok(())
    }

    /// Replace one metric's source priority at runtime (DEV-04, BE-16). While
    /// a ride runs, a resolved source that changes is written to the ride as
    /// one `SourceSwitch` intervention at the current ride time and block
    /// index; the control role is never touched and no device reconnects.
    /// The new source takes effect on the next snapshot (its newest recorded
    /// sample becomes the reading), within one sample step.
    pub fn set_metric_priority(
        &mut self,
        ports: &mut SessionPorts<'_>,
        metric: Metric,
        order: Vec<DeviceId>,
    ) -> Result<SessionSnapshot, AppError> {
        let before = self.resolved_sources();
        let mut next = self.settings.source_priority.clone();
        next.set_order(metric, order)?;
        self.settings.source_priority = next;
        self.record_source_changes(ports, &before)?;
        Ok(self.snapshot(ports))
    }

    /// Replace the whole per-metric source priority at once (DEV-04, BE-16).
    /// Same mid-ride marker behaviour as [`Self::set_metric_priority`].
    pub fn set_source_priority(
        &mut self,
        ports: &mut SessionPorts<'_>,
        priority: SourcePriority,
    ) -> Result<SessionSnapshot, AppError> {
        let before = self.resolved_sources();
        self.settings.source_priority = priority;
        self.record_source_changes(ports, &before)?;
        Ok(self.snapshot(ports))
    }

    /// Assign a DEV-04 role to a registered device (BE-16). A refused
    /// assignment (a second control device, taking control away, a device
    /// without a Control Point, or a metric role the device cannot measure)
    /// is [`AppError::RoleRefused`] with its name and leaves the entry
    /// untouched.
    pub fn assign_role(
        &mut self,
        device_id: &DeviceId,
        role: DeviceRole,
    ) -> Result<DeviceEntry, AppError> {
        Ok(self.devices.assign_role(device_id, role)?.clone())
    }

    /// Assign a DEV-04 role and let the port's control link follow the role
    /// (BE-16, #554): promoting a controllable trainer to `control` when no
    /// other device holds it adopts that trainer's capabilities and requests
    /// control on the port — the same path pairing and the remembered
    /// reconnect take — so the ERG loop writes to it and
    /// [`Self::erg_regulates_on`] names it. A device that already holds
    /// `control` keeps it (no hand-over between two connected trainers), a
    /// second device cannot take it while it is held, a device without the
    /// Control Point cannot take it, and a metric role needs the capability
    /// it names; every refusal leaves the entry and the port untouched.
    pub fn set_role(
        &mut self,
        ports: &mut SessionPorts<'_>,
        device_id: &DeviceId,
        role: DeviceRole,
    ) -> Result<DeviceEntry, AppError> {
        let entry = self.assign_role(device_id, role)?;
        if entry.role == DeviceRole::Control && entry.capabilities.control {
            self.set_trainer_capabilities(&entry.capabilities);
            let control = ports.trainer.request_control();
            let at_epoch_ms = ports.clock.epoch_millis() as i64;
            self.complete_role_control(device_id, control, at_epoch_ms);
        }
        Ok(entry)
    }

    /// The completion half of a role change whose control request the port
    /// answered (DEV-04, BE-16, #554, BE-14): a refused control request marks
    /// the promoted trainer `degraded` — the role stays, the device line says
    /// it is not ready, and the reconnect path re-requests control.
    pub fn complete_role_control(
        &mut self,
        device_id: &DeviceId,
        control: Result<(), sb_ports::PortError>,
        at_epoch_ms: i64,
    ) {
        if control.is_err() {
            let _ =
                self.devices
                    .transition(device_id, sb_domain::DeviceState::Degraded, at_epoch_ms);
        }
    }

    /// Record a successful connect (#286): the contention note clears and the
    /// consecutive-failure count resets.
    pub(super) fn note_connect_success(&mut self, device: &DeviceId) {
        note_connect_success_in(
            &mut self.devices,
            &mut self.connect_failures,
            &mut self.worked_before,
            device,
        );
    }

    /// Record an adapter connection-limit refusal on the device line (DEV-14,
    /// device report F4) without touching the contention counters: the
    /// pairing/add path writes no contention note, only the limit sentence.
    pub(crate) fn note_connection_limit(&mut self, device: &DeviceId, error: &PortError) {
        note_connection_limit_in(&mut self.devices, device, error);
    }

    /// Record one failed connect attempt (#286): an adapter-classified busy /
    /// permission refusal is named at once; otherwise a device that paired and
    /// worked before is named after three consecutive failures as "not
    /// answering". The words never claim another program for certain.
    pub(super) fn note_connect_failure(&mut self, device: &DeviceId, error: &PortError) {
        note_connect_failure_in(
            &mut self.devices,
            &mut self.connect_failures,
            &self.worked_before,
            device,
            error,
        );
    }

    /// `pair_trainer` (PLT-15): scan, connect, request control through the one
    /// port, recording every DEV-05 state in the registry (BE-15). The
    /// capabilities the connect answered with are applied to the host
    /// (DEV-01): a read-only trainer records without a setpoint write.
    pub fn pair(
        &mut self,
        ports: &mut SessionPorts<'_>,
        timeout: std::time::Duration,
    ) -> Result<Paired, AppError> {
        let before = self.resolved_sources();
        let at_epoch_ms = ports.clock.epoch_millis() as i64;
        let paired = pair_registered(ports.trainer, timeout, &mut self.devices, at_epoch_ms)?;
        self.set_trainer_capabilities(&paired.capabilities);
        self.record_source_changes(ports, &before)?;
        Ok(paired)
    }

    /// Connect one more device beside the trainer (DEV-02, DEV-05): a sensor
    /// discovery found is added to the registry and starts streaming without
    /// ending a running ride — the ride keeps its id, its clock and its
    /// samples, and the device's readings arrive under `SourceId(device,
    /// metric)` on the next `pump`. A sensor is never a control source
    /// (DEV-04): no setpoint is written.
    ///
    /// The registry records `Connecting` then `Ready` with the capabilities
    /// the connect answered with (its role and metrics follow them); a failed
    /// connect leaves a known device `Lost`.
    pub fn add_device(
        &mut self,
        ports: &mut SessionPorts<'_>,
        device_id: &DeviceId,
    ) -> Result<DeviceEntry, AppError> {
        self.add_device_with(ports.trainer, ports.log, ports.clock, device_id)
    }

    /// See [`Self::add_device`], over the trainer, log and clock ports
    /// directly: the device pairing use case (BE-48) connects the named device
    /// through exactly this path without holding a [`SessionPorts`] bundle.
    pub(crate) fn add_device_with(
        &mut self,
        trainer: &mut dyn TrainerPort,
        log: &mut dyn RideLogPort,
        clock: &dyn ClockPort,
        device_id: &DeviceId,
    ) -> Result<DeviceEntry, AppError> {
        let before = self.resolved_sources();
        let at_epoch_ms = clock.epoch_millis() as i64;
        let name = self
            .devices
            .get(device_id)
            .map(|entry| entry.name.clone())
            .or_else(|| self.devices.advertised_name(device_id).map(str::to_owned))
            .unwrap_or_else(|| device_id.as_str().to_owned());
        let result = match trainer.connect(device_id) {
            Ok(capabilities) => {
                let entry = self
                    .devices
                    .connected(device_id, &name, &capabilities, at_epoch_ms)?
                    .clone();
                self.clear_remembered_retry(device_id);
                self.note_connect_success(device_id);
                self.record_source_changes_with(log, clock, &before)?;
                Ok(entry)
            }
            Err(error) => {
                self.note_connect_failure(device_id, &error);
                if let Some(state) = self.devices.get(device_id).map(|entry| entry.state) {
                    if matches!(state, DeviceState::Idle | DeviceState::Scanning) {
                        let _ = self.devices.transition(
                            device_id,
                            DeviceState::Connecting,
                            at_epoch_ms,
                        );
                    }
                    let _ = self
                        .devices
                        .transition(device_id, DeviceState::Lost, at_epoch_ms);
                }
                Err(AppError::Port(error))
            }
        };
        if self.running.is_some() {
            let synced = self.sync_connection_log_with(log, clock);
            if result.is_ok() {
                synced?;
            }
        }
        result
    }

    /// Follow the port's DEV-05 state into the registry for the device that
    /// holds the control role (DEV-05: the state is exposed per device). Only
    /// a move the domain machine allows is applied; a jump it does not allow
    /// (e.g. `lost` straight back to `ready`) belongs to the reconnect use
    /// case (DEV-07, BE-18). While the reconnect ladder runs, that use case
    /// owns the control device state and the port's per-attempt `lost` must
    /// not overwrite the exposed `reconnecting`.
    ///
    /// Public for the shell's device reads (#334): `devices_state()` and
    /// `device_readings()` ask the port for its control state at stand too,
    /// where no ride tick runs, so a dropped control link reads `lost`.
    pub fn sync_control_state(&mut self, port_state: DeviceState, at_epoch_ms: i64) {
        if self.reconnecting() {
            return;
        }
        let Some(entry) = self.devices.control_entry().cloned() else {
            return;
        };
        if entry.state == port_state || !entry.state.can_move_to(port_state) {
            return;
        }
        let _ = self.devices.transition(&entry.id, port_state, at_epoch_ms);
    }

    /// Follow the port's linked devices into the registry for the sensors
    /// (HR-Tracker #236, B1): a registered non-control device in `ready` or
    /// `degraded` whose link the port no longer holds moves to `lost`. Called
    /// on every ride tick and pump, and by the shell before each device read,
    /// so a strap that is taken off reads `lost` / `Not connected` instead of
    /// a fake `Ready`. Returns the devices that just lost their link — the
    /// loss edge the reconnect ladder and the gap cause read (DEV-07, DEV-06).
    pub fn sync_linked_devices(
        &mut self,
        trainer: &mut dyn TrainerPort,
        at_epoch_ms: i64,
    ) -> Vec<DeviceId> {
        let linked = trainer.linked_devices();
        let before: Vec<DeviceId> = self
            .devices
            .entries()
            .iter()
            .filter(|entry| matches!(entry.state, DeviceState::Ready | DeviceState::Degraded))
            .map(|entry| entry.id.clone())
            .collect();
        self.devices.sync_linked_devices(&linked, at_epoch_ms);
        before
            .into_iter()
            .filter(|id| {
                self.devices
                    .get(id)
                    .is_some_and(|entry| entry.state == DeviceState::Lost)
            })
            .collect()
    }
}
