//! The UI ↔ shell contract.
//!
//! The web UI is a view over commands; it never sees a domain type, a port or a
//! device. This crate is the one place where a ride becomes JSON, which is what
//! keeps `serde` out of `sb-domain` and `sb-ports` (ADR-0004) while still
//! giving the UI something to render.
//!
//! Field names are camelCase because that is what the TypeScript side reads;
//! the mapping is explicit rather than a global rename so a wire change is a
//! compile error here, not a silent one in the UI.

#![forbid(unsafe_code)]

use serde::Serialize;
use ts_rs::TS;

/// One row the live view plots (W2). Numeric fields are optional because a
/// missing strap is `N.A.` on screen, not a zero (LIVE-01).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SampleDto {
    pub seq: u64,
    pub t_ms: i64,
    pub power_w: Option<u16>,
    pub cadence_rpm: Option<u8>,
    pub heart_rate_bpm: Option<u8>,
}

impl From<&sb_domain::Sample> for SampleDto {
    fn from(s: &sb_domain::Sample) -> Self {
        Self {
            seq: s.seq,
            t_ms: s.at.as_millis(),
            power_w: s.power.map(|w| w.value()),
            cadence_rpm: s.cadence_rpm,
            heart_rate_bpm: s.heart_rate_bpm,
        }
    }
}

/// Everything the workout screen needs for one frame. Deliberately flat: the
/// UI composes, the core decides.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RideStateDto {
    pub ride_id: String,
    pub elapsed_ms: i64,
    pub target_w: Option<u16>,
    /// §9.2 state name, lower-case, as the UI's status strip shows it.
    pub setpoint: &'static str,
    pub paused: bool,
    pub enforcing: bool,
    pub samples: usize,
}

pub mod ts;

pub fn setpoint_name(state: sb_domain::SetpointState) -> &'static str {
    use sb_domain::SetpointState as S;
    match state {
        S::Idle => "idle",
        S::Requested => "requested",
        S::Applied => "applied",
        S::Drift => "drift",
        S::Retrying => "retrying",
        S::Advisory => "advisory",
        S::Warned => "warned",
        S::Diverted => "diverted",
        S::Resolved => "resolved",
    }
}

/// Map a live session to the view model.
pub fn ride_state(ride: &sb_app::RideSession<'_>) -> RideStateDto {
    let setpoint = ride.setpoint();
    RideStateDto {
        ride_id: ride.ride().as_str().to_owned(),
        elapsed_ms: ride.ride_time().as_millis(),
        target_w: setpoint.target().map(|w| w.value()),
        setpoint: setpoint_name(setpoint.state()),
        paused: ride.is_paused(),
        enforcing: setpoint.is_enforcing(),
        samples: ride.samples().len(),
    }
}

/// An error as the UI receives it. `retryable` is decided by the application
/// layer, so the UI never learns what a `PortError` is.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ErrorDto {
    pub message: String,
    pub retryable: bool,
}

impl From<&sb_app::AppError> for ErrorDto {
    fn from(e: &sb_app::AppError) -> Self {
        Self {
            message: e.to_string(),
            retryable: e.is_retryable(),
        }
    }
}

/// What this client can do (PLT-12: a property of the device in hand).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct CapabilitiesDto {
    pub ble: bool,
    pub ant: bool,
    pub platform: String,
}

/// The result of pairing, as the pre-ride check renders it (PLT-15).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct PairedDto {
    pub device_id: String,
    pub control: bool,
    pub power: bool,
    pub cadence: bool,
    pub elapsed_ms: u64,
}
