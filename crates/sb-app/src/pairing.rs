//! Pairing: the part of the three-tap path that owns the radio (PLT-15).
//!
//! Discovery, connect and control permission are a use case, not a screen
//! concern: the screen calls one function and renders its result.

use std::time::Duration;

use sb_domain::DeviceId;
use sb_ports::{Capabilities, TrainerPort};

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
    let mut found = trainer.scan(timeout)?;
    if found.is_empty() {
        return Err(AppError::NoTrainer(timeout.as_millis() as u64));
    }
    found.sort_by_key(|d| !d.controllable);

    let mut last_error = None;
    for candidate in found {
        match trainer.connect(&candidate.id) {
            Ok(capabilities) => {
                if capabilities.control {
                    trainer.request_control()?;
                }
                return Ok(Paired {
                    device: candidate.id,
                    capabilities,
                    control: capabilities.control,
                });
            }
            Err(e) => last_error = Some(e),
        }
    }
    Err(last_error.map_or(
        AppError::NoTrainer(timeout.as_millis() as u64),
        AppError::Port,
    ))
}
