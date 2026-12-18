//! Pairing: the part of the three-tap path that owns the radio (PLT-15).
//!
//! Discovery, connect and control permission are a use case, not a screen
//! concern: the screen calls one function and renders its result.
//!
//! [`pair_registered`] is the pairing BE-15 uses: the same scan → connect →
//! request-control path, with every DEV-05 state recorded in the device
//! registry ([`crate::DeviceRegistry`]). [`pair`] is the one-scope form of the
//! first slice and keeps its signature.

use std::time::Duration;

use sb_domain::{DeviceId, DeviceState};
use sb_ports::{Capabilities, TrainerPort};

use crate::devices::DeviceRegistry;
use crate::error::AppError;

/// A trainer that answered, connected, and (if it can) accepted control.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paired {
    pub device: DeviceId,
    pub capabilities: Capabilities,
    /// `false` = read-only trainer (DEV-01): recording is allowed, ERG is not.
    pub control: bool,
}

impl Paired {
    /// The labelled reason the trainer is read-only (DEV-01), `None` when it
    /// accepts control writes. The reason is quoted on every refused control
    /// write and on the pre-ride check.
    pub fn read_only_reason(&self) -> Option<&'static str> {
        if self.control {
            None
        } else {
            Some(
                self.capabilities
                    .read_only_reason()
                    .unwrap_or(sb_ports::READ_ONLY_TRAINER_REASON),
            )
        }
    }
}

/// Scan, connect, request control.
///
/// Preference order is deliberate: a controllable trainer first (the athlete
/// opened the app to ride), then any trainer for a record-only session.
/// A peripheral that advertises FTMS without Control Point is still returned,
/// with `control == false`, because DEV-01 forbids failing the ride over it.
pub fn pair(trainer: &mut dyn TrainerPort, timeout: Duration) -> Result<Paired, AppError> {
    let mut registry = DeviceRegistry::new();
    pair_registered(trainer, timeout, &mut registry, 0)
}

/// Scan, connect, request control — with the registry recording every DEV-05
/// state (DEV-05, BE-15).
///
/// The controllable candidates a scan finds are `Scanning`; the candidate
/// under a connect attempt moves to `Connecting`; a successful connect is
/// `Ready` with its capabilities, role and metrics, a failed one `Lost`; the
/// candidates the scan leaves behind go back to `Idle`. `at_epoch_ms` stamps
/// every move for the connection log (BE-20).
pub fn pair_registered(
    trainer: &mut dyn TrainerPort,
    timeout: Duration,
    registry: &mut DeviceRegistry,
    at_epoch_ms: i64,
) -> Result<Paired, AppError> {
    let mut found = match trainer.scan(timeout) {
        Ok(found) => found,
        Err(error) => {
            let _ = registry.scan_failed(at_epoch_ms);
            return Err(AppError::Port(error));
        }
    };
    if found.is_empty() {
        return Err(AppError::NoTrainer(timeout.as_millis() as u64));
    }
    registry.discovered(&found, at_epoch_ms)?;
    found.sort_by_key(|d| !d.controllable);

    let mut last_error = None;
    for candidate in found {
        // A candidate the scan put in `Scanning` enters the connect attempt;
        // a device that is already connected (re-pair) keeps its state.
        if registry.get(&candidate.id).map(|entry| entry.state) == Some(DeviceState::Scanning) {
            registry.transition(&candidate.id, DeviceState::Connecting, at_epoch_ms)?;
        }
        match trainer.connect(&candidate.id) {
            Ok(capabilities) => {
                registry.connected(&candidate.id, &candidate.name, &capabilities, at_epoch_ms)?;
                if capabilities.control {
                    if let Err(error) = trainer.request_control() {
                        // The link answered the connect but not the control
                        // request: the device is degraded, not ready.
                        let _ =
                            registry.transition(&candidate.id, DeviceState::Degraded, at_epoch_ms);
                        let _ = registry.finish_scan(at_epoch_ms);
                        return Err(AppError::Port(error));
                    }
                }
                let _ = registry.finish_scan(at_epoch_ms);
                return Ok(Paired {
                    device: candidate.id,
                    capabilities,
                    control: capabilities.control,
                });
            }
            Err(e) => {
                if registry.get(&candidate.id).is_some() {
                    registry.transition(&candidate.id, DeviceState::Lost, at_epoch_ms)?;
                }
                last_error = Some(e);
            }
        }
    }
    let _ = registry.finish_scan(at_epoch_ms);
    Err(last_error.map_or(
        AppError::NoTrainer(timeout.as_millis() as u64),
        AppError::Port,
    ))
}
