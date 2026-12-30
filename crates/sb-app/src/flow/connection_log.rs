//! The per-ride connection log (BE-20, DEV-10, ERG-04): the projection of the
//! state machines' event lists into the ride's connection log and its
//! persistence through the log port.
//!
//! Requirement ids in this module: BE-20, BE-48, BE-49, DEV-10, ERG-04

use super::*;
use std::collections::BTreeMap;

impl SessionHost {
    /// The per-ride connection log of the current (or last finished) ride,
    /// oldest first (DEV-10, ERG-04, BE-20). It is a projection of the state
    /// machines' own event lists: device transitions, setpoint attempts,
    /// fault decisions, notice transitions and reconnect attempts — nothing
    /// is recorded here that those lists do not hold.
    pub fn connection_log(&self) -> &[ConnectionLogEntry] {
        &self.connection_log
    }

    /// Project every source event not yet in the connection log (in-memory
    /// only; the store write happens in [`Self::persist_connection_log`]).
    pub(super) fn sync_connection_log_in_memory(&mut self, clock: &dyn ClockPort) {
        let (fresh, next_cursors) = {
            let Some(running) = self.running.as_ref() else {
                return;
            };
            let ride_time = running.ride.ride_time(clock);
            let now_epoch_ms = clock.epoch_millis() as i64;
            let transitions = self.devices.transitions();
            let setpoint = running.ride.setpoint().attempts();
            let faults = running.ride.fault_events();
            let notices = running.notice_book.log();
            let reconnects = running.reconnect_attempts.as_slice();
            let cursors = self.connection_cursors;
            let mut fresh: Vec<ConnectionLogEntry> = Vec::new();
            for transition in transitions.iter().skip(cursors.devices) {
                // The registry stamps an epoch; the log is ride-relative like
                // every other ride event. The delta is the gap between the
                // transition and this projection, exact for the immediate
                // syncs below (and across a pause, where ride time stands).
                let late_ms = now_epoch_ms.saturating_sub(transition.at_epoch_ms).max(0);
                let at_ms = (ride_time.as_millis() - late_ms).max(0);
                fresh.push(ConnectionLogEntry::device(
                    Millis::from_millis(at_ms),
                    transition.device.clone(),
                    transition.from,
                    transition.to,
                ));
            }
            for attempt in setpoint.iter().skip(cursors.setpoint) {
                fresh.push(ConnectionLogEntry::from_setpoint_attempt(attempt));
            }
            for event in faults.iter().skip(cursors.faults) {
                fresh.push(ConnectionLogEntry::from_fault_event(event));
            }
            for entry in notices.iter().skip(cursors.notices) {
                fresh.push(ConnectionLogEntry::from_notice_log_entry(entry));
            }
            for attempt in reconnects.iter().skip(cursors.reconnects) {
                fresh.push(ConnectionLogEntry::from_reconnect_attempt(attempt));
            }
            let next = ConnectionCursors {
                devices: transitions.len(),
                setpoint: setpoint.len(),
                faults: faults.len(),
                notices: notices.len(),
                reconnects: reconnects.len(),
            };
            (fresh, next)
        };
        self.connection_cursors = next_cursors;
        if !fresh.is_empty() {
            let mut fresh = fresh;
            // Stable chronological merge; for equal timestamps the collection
            // order (device, setpoint, fault, notice, reconnect) is causal.
            fresh.sort_by_key(|entry| entry.at.as_millis());
            self.connection_log.extend(fresh);
        }
    }

    /// Append every connection-log row not yet written to the ride record
    /// through the log port. One row is one transaction, like an intervention.
    fn persist_connection_log(&mut self, log: &mut dyn RideLogPort) -> Result<(), AppError> {
        let Some(ride) = self
            .running
            .as_ref()
            .map(|running| running.ride.ride().clone())
        else {
            return Ok(());
        };
        let start = self.connection_persisted;
        for entry in self.connection_log.iter().skip(start) {
            log.append_connection_entry(&ride, entry)?;
        }
        self.connection_persisted = self.connection_log.len();
        Ok(())
    }

    /// Project the state machines' events into the connection log and write
    /// the new rows through the ride record (DEV-10, ERG-04, BE-20).
    pub(super) fn sync_connection_log(
        &mut self,
        ports: &mut SessionPorts<'_>,
    ) -> Result<(), AppError> {
        self.sync_connection_log_with(ports.log, ports.clock)
    }

    /// See [`Self::sync_connection_log`], over the log and clock ports
    /// directly (BE-48 pairing and BE-49 forget hold their own ports, no
    /// [`SessionPorts`]).
    pub(crate) fn sync_connection_log_with(
        &mut self,
        log: &mut dyn RideLogPort,
        clock: &dyn ClockPort,
    ) -> Result<(), AppError> {
        self.sync_connection_log_in_memory(clock);
        self.persist_connection_log(log)
    }

    /// CLU-16: the streams this device consumes from a foreign owner — the
    /// peripheral and the owner device it is proxied through. At attach and
    /// on every path change one `device` row with `event=proxy via=<device
    /// id>` goes into the ride's connection log (no new ride table, no new
    /// kind word); a stream that leaves the live list (stale or owner gone)
    /// drops out of the map so its resume records the path again. The new
    /// rows are persisted through the log port like every other row.
    pub fn sync_proxy_paths(
        &mut self,
        paths: &[(DeviceId, DeviceId)],
        log: &mut dyn RideLogPort,
        clock: &dyn ClockPort,
    ) {
        let Some(at_ms) = self
            .running
            .as_ref()
            .map(|running| running.ride.ride_time(clock).as_millis())
        else {
            return;
        };
        let live: BTreeMap<DeviceId, DeviceId> = paths
            .iter()
            .map(|(device, via)| (device.clone(), via.clone()))
            .collect();
        self.proxy_paths
            .retain(|device, _| live.contains_key(device));
        for (device, via) in &live {
            if self.proxy_paths.get(device) == Some(via) {
                continue;
            }
            self.connection_log.push(ConnectionLogEntry::proxy(
                Millis::from_millis(at_ms),
                device.clone(),
                via.clone(),
            ));
            self.proxy_paths.insert(device.clone(), via.clone());
        }
        if let Err(error) = self.persist_connection_log(log) {
            let _ = error;
        }
    }
}
