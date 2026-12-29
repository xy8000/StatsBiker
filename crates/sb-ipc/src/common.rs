//! The shared base DTOs every screen reads: the live sample, the ride state,
//! the error, the client capabilities and the pairing result.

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
    // The projection deliberately carries no `speed_kmh`: this DTO is the row
    // the live view plots (LIVE-01's ten numbers, LIVE-02's two axes, LIVE-10)
    // and no v0.1 screen shows speed (ADR-0009). The reading is stored in the
    // ride record and leaves the app through the export.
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

/// The DEV-05 state-machine word for one device line (PLT-15). Adapters may
/// not invent states; this is the vocabulary the UI prints. The words live in
/// the domain's state machine ([`sb_domain::DeviceState::word`]).
pub fn device_state_name(state: sb_domain::DeviceState) -> &'static str {
    state.word()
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
///
/// A connect, scan or pair failure also answers the named reason word (F3,
/// DEV-01, PLT-19) and the copy key of its reason line: the UI reads
/// `copyKey` from the string table (one key per word) and never prints an OS
/// error text. A refused role assignment answers the same shape from the
/// role-refusal vocabulary (DEV-04, issue 554). `reason` and `copyKey` are
/// absent on every other error.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ErrorDto {
    pub message: String,
    pub retryable: bool,
    #[ts(optional = nullable)]
    pub reason: Option<String>,
    #[ts(optional = nullable)]
    pub copy_key: Option<String>,
}

impl From<&sb_app::AppError> for ErrorDto {
    fn from(e: &sb_app::AppError) -> Self {
        // F3 (DEV-01, PLT-19): a connect, scan or pair failure answers the
        // named reason word, its copy key and the vocabulary's English
        // sentence — the adapter's own OS text never reaches this DTO.
        if let sb_app::AppError::Port(port) = e
            && let Some(reason) = port.failure_reason()
        {
            return Self {
                message: reason.sentence().to_owned(),
                retryable: !port.is_permanent(),
                reason: Some(reason.word().to_owned()),
                copy_key: Some(reason.copy_key().to_owned()),
            };
        }
        // DEV-04 (issue 554): a refused role assignment answers its named
        // reason word and its copy key — the sheet prints the catalogue
        // sentence, never the wire reason.
        if let sb_app::AppError::RoleRefused { reason, .. } = e {
            return Self {
                message: reason.sentence().to_owned(),
                retryable: false,
                reason: Some(reason.word().to_owned()),
                copy_key: Some(reason.copy_key().to_owned()),
            };
        }
        Self {
            message: e.to_string(),
            retryable: e.is_retryable(),
            reason: None,
            copy_key: None,
        }
    }
}

impl From<sb_domain::DeviceFailure> for ErrorDto {
    /// The one answer of a named device failure (F3, DEV-01, PLT-19): the
    /// word, its copy key, the English sentence and the retry rule of the
    /// vocabulary — the shell's own bounded-wait timeout answers with this.
    fn from(reason: sb_domain::DeviceFailure) -> Self {
        Self {
            message: reason.sentence().to_owned(),
            retryable: reason.retryable(),
            reason: Some(reason.word().to_owned()),
            copy_key: Some(reason.copy_key().to_owned()),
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

// --- Workout library, plan and the three-tap flow (PLT-15, WKT-19) ----------
