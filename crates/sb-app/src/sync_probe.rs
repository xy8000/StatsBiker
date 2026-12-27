//! The credential probe (Operator finding V17-3, 2026-12-25): after a key is
//! saved the app attempts the connection by itself and shows the answer —
//! without a ride being uploaded and without another tap.
//!
//! [`probe_credential`] reads the stored credential state against the keystore
//! ([`credential_state`], BE-61) and makes **one** lightweight authenticated
//! read of the destination through [`CredentialProbePort`] (the same client
//! and endpoint vocabulary as the upload, no ride):
//!
//! * `Accepted` — the destination answered the key. Nothing is written; the
//!   credential stays `saved` and the status reads `synced`.
//! * `AuthRejected` — 401/403: the stored credential record is marked
//!   `rejected` ([`mark_rejected`], SYNC-09), so the existing rejected state
//!   (`HTTP 401`, `Paused`, `Replace key`) stands.
//! * `Failed` — any other answer or no answer at all: the reason travels back
//!   redacted; nothing is written and the credential stays as it is.
//!
//! No credential value leaves this module: the key is read from the keystore
//! as a [`Secret`], the request's `Debug` prints it redacted, and the error
//! text answered is scrubbed through [`redact_credentials`] (§2.3 item 12,
//! D-V4-12).

use sb_ports::{
    CredentialProbeOutcome, CredentialProbePort, CredentialProbeReport, CredentialProbeRequest,
    SecretPort, SyncCredentialState, SyncCredentialsPort, SyncDestination, redact_credentials,
};

use crate::error::AppError;
use crate::sync_credential::{
    CredentialView, credential_reference, credential_state_for, mark_rejected_for,
};

/// The one destination of the slice (D-V4-2, Q43 = a): Intervals.icu.
const DESTINATION: SyncDestination = SyncDestination::Intervals;

/// The reason answered when there is no usable key to probe with: nothing was
/// sent. A fixed line, never a credential.
pub const NO_CREDENTIAL_REASON: &str = "no API key is saved";

/// The ports one credential probe works over (Operator finding V17-3).
pub struct CredentialProbePorts<'a> {
    /// The stored credential record (state `saved` / `rejected`, checked
    /// against the keystore).
    pub records: &'a mut dyn SyncCredentialsPort,
    /// The keystore the key is read from.
    pub secrets: &'a dyn SecretPort,
    /// The destination's lightweight authenticated read.
    pub probe: &'a dyn CredentialProbePort,
}

/// What one credential probe found (Operator finding V17-3): the outcome word,
/// the HTTP status when one reached the server, the redacted reason for a
/// refusal or failure and the credential view after the probe (a 401/403 has
/// marked the record `rejected`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialProbeView {
    /// `accepted`, `rejected` or `failed`.
    pub outcome: CredentialProbeOutcome,
    /// The HTTP status of the answer; `None` when no HTTP answer arrived.
    pub http_status: Option<u16>,
    /// The redacted reason line for a refusal or failure; `None` when the key
    /// was accepted.
    pub error_text: Option<String>,
    /// The credential record after the probe (never the key).
    pub credential: CredentialView,
}

impl CredentialProbeView {
    /// The contract word of the outcome (`accepted`, `rejected`, `failed`).
    pub fn outcome_word(&self) -> &'static str {
        self.outcome.word()
    }
}

/// Probe the destination with the stored key (Operator finding V17-3,
/// 2026-12-25).
///
/// Without a usable credential nothing is sent and the answer is `Failed` with
/// [`NO_CREDENTIAL_REASON`]. Otherwise one [`CredentialProbePort`] call is made
/// with the keystore's key; a 401/403 marks the stored credential `rejected`
/// and every text answered is scrubbed of credential forms. No ride is
/// uploaded, no queue row and no audit row is written.
pub fn probe_credential(ports: CredentialProbePorts<'_>) -> Result<CredentialProbeView, AppError> {
    probe_credential_for(DESTINATION, ports)
}

/// [`probe_credential`] for any destination (#455): read `destination`'s
/// stored credential against the keystore, call the probe of that destination
/// with its key, and apply the answer to that destination's record only. A
/// 401/403 marks only `destination` rejected; every other destination's
/// credential record and queue stay untouched.
pub fn probe_credential_for(
    destination: SyncDestination,
    ports: CredentialProbePorts<'_>,
) -> Result<CredentialProbeView, AppError> {
    let CredentialProbePorts {
        records,
        secrets,
        probe,
    } = ports;
    let view = credential_state_for(destination, records, secrets)?;
    if view.state == SyncCredentialState::None {
        return Ok(failed_without_request(view, NO_CREDENTIAL_REASON));
    }
    let key = match secrets.read(&credential_reference(destination))? {
        Some(key) => key,
        None => return Ok(failed_without_request(view, NO_CREDENTIAL_REASON)),
    };
    let report = match probe.probe_credential(&CredentialProbeRequest {
        destination,
        api_key: key,
    }) {
        Ok(report) => report,
        Err(error) => {
            return Ok(CredentialProbeView {
                outcome: CredentialProbeOutcome::Failed,
                http_status: None,
                error_text: Some(redact_credentials(&error.to_string())),
                credential: view,
            });
        }
    };
    finish(destination, records, view, report)
}

/// Apply the probe's answer: a 401/403 marks the record `rejected`, and every
/// reason line is scrubbed once more before it leaves the core.
fn finish(
    destination: SyncDestination,
    records: &mut dyn SyncCredentialsPort,
    view: CredentialView,
    report: CredentialProbeReport,
) -> Result<CredentialProbeView, AppError> {
    let credential = match report.outcome {
        CredentialProbeOutcome::Accepted => view,
        CredentialProbeOutcome::AuthRejected => mark_rejected_for(destination, records)?,
        CredentialProbeOutcome::Failed => view,
    };
    let error_text = match report.outcome {
        CredentialProbeOutcome::Accepted => None,
        _ => report.error_text.map(|text| redact_credentials(&text)),
    };
    Ok(CredentialProbeView {
        outcome: report.outcome,
        http_status: report.http_status,
        error_text,
        credential,
    })
}

/// The answer when no key was usable: nothing was sent and the credential
/// view is unchanged (`state: none`).
fn failed_without_request(view: CredentialView, reason: &str) -> CredentialProbeView {
    CredentialProbeView {
        outcome: CredentialProbeOutcome::Failed,
        http_status: None,
        error_text: Some(reason.to_string()),
        credential: view,
    }
}
