//! The upload and ride-file doubles (BE-56, D-V4-7, SYNC-01, SYNC-03).
//!
//! [`FakeUpload`] implements [`UploadPort`] in memory: it records every
//! [`UploadRequest`] and answers from a scripted queue or, when the queue is
//! empty, by the destination's documented de-duplication rule — the first
//! upload of an `external_id` answers `Uploaded` with a remote id, a second
//! upload of the same id answers `AlreadySynced` with the same remote id.
//! That is the fake HTTP server's rule of BE-54 without a socket, so a
//! use-case test can prove the call path, the `external_id` and the bytes of
//! the request without a network (R4 keeps the client adapter out of
//! `sb-app`'s tests; BE-57 proves the same path over the real fake server).
//!
//! [`FakeRideFile`] implements [`RideFilePort`] and renders deterministic
//! bytes derived from the export model, recording the model and the format it
//! was asked for. A use-case test can therefore assert that the model handed
//! to the port is `ride_export(record)` of the same stored ride and that the
//! bytes the upload carried are exactly the port's render of it. The real FIT
//! bytes come from `sb-adapter-export::RideFiles`, which delegates to
//! `export` and is tested there.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use sb_domain::{ExportFormat, ExportModel, RemoteActivity, RideId};
use sb_ports::{
    ActivityRequest, CredentialProbeOutcome, CredentialProbePort, CredentialProbeReport,
    CredentialProbeRequest, PortError, RemoteActivityPort, RideFilePort, Secret, SyncDestination,
    UploadOutcome, UploadPort, UploadReport, UploadRequest,
};

/// One upload call as [`FakeUpload`] recorded it.
///
/// `api_key` is the [`Secret`] the request carried: its `Debug` prints
/// `Secret(••••)`, so a failing assertion never echoes the key. `fit_bytes`
/// are the bytes the request carried, as they were sent. The mapped fields
/// (`name`, `description`, `private`, `sport_type`) are the request's
/// [`UploadFields`](sb_ports::UploadFields) — each `None` when the
/// destination's field mapping opted it out (SYNC-12, BE-81).
#[derive(Clone)]
pub struct CapturedUpload {
    pub destination: SyncDestination,
    pub ride_id: RideId,
    pub external_id: String,
    pub file_name: String,
    pub fit_bytes: Vec<u8>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub private: Option<bool>,
    pub sport_type: Option<String>,
    pub api_key: Secret,
}

impl fmt::Debug for CapturedUpload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CapturedUpload")
            .field("destination", &self.destination)
            .field("ride_id", &self.ride_id)
            .field("external_id", &self.external_id)
            .field("file_name", &self.file_name)
            .field("fit_bytes_len", &self.fit_bytes.len())
            .field("name", &self.name)
            .field("description", &self.description)
            .field("private", &self.private)
            .field("sport_type", &self.sport_type)
            .field("api_key", &self.api_key)
            .finish()
    }
}

impl From<&UploadRequest> for CapturedUpload {
    fn from(request: &UploadRequest) -> Self {
        Self {
            destination: request.destination,
            ride_id: request.ride_id.clone(),
            external_id: request.external_id.clone(),
            file_name: request.file_name.clone(),
            fit_bytes: request.fit_bytes.clone(),
            name: request.fields.name.clone(),
            description: request.fields.description.clone(),
            private: request.fields.private,
            sport_type: request.fields.sport_type.clone(),
            api_key: request.api_key.clone(),
        }
    }
}

/// In-memory [`UploadPort`] double (BE-56).
///
/// Scripted answers (including errors) are consumed in order; with no script
/// left, the destination's documented rule answers: a new `external_id` is
/// `Uploaded` with a remote id, a repeated one is `AlreadySynced` with the
/// remote id it was first given. Every call is recorded — a switch that is
/// off leaves [`FakeUpload::call_count`] at zero.
#[derive(Default)]
pub struct FakeUpload {
    state: RefCell<UploadState>,
}

/// The offline-proof upload double (BE-75, PLT-05, D-V4-15): [`UploadPort::upload`]
/// **panics if called**, so a ride path that reaches the upload port fails the
/// test loudly instead of answering an upload. [`Self::call_count`] stays
/// readable for the zero-call assertion (`0` on a pass that never called it).
///
/// The shell wires it through `Shell::from_runtime_with_upload`; the `sb-app`
/// use-case tests pass it straight into `upload_finalised_ride` / `run_due`.
/// Cloning shares the one call counter, so a test keeps a probe beside the
/// boxed double it hands over and asserts zero calls after the run.
#[derive(Clone, Default)]
pub struct PanickingUpload {
    calls: Arc<AtomicUsize>,
}

impl PanickingUpload {
    /// A fresh double: zero calls so far, panics on the first one.
    pub fn new() -> Self {
        Self::default()
    }

    /// How many times `upload` was called — always `0` in a passing test,
    /// because the first call panics.
    pub fn call_count(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl UploadPort for PanickingUpload {
    fn upload(&self, _request: &UploadRequest) -> Result<UploadReport, PortError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        panic!(
            "PLT-05: the upload port was called — a ride never needs a connection, \
             this offline path must make zero upload calls"
        );
    }
}

#[derive(Default)]
struct UploadState {
    requests: Vec<CapturedUpload>,
    answers: VecDeque<Result<UploadReport, PortError>>,
    /// The remote id each accepted `external_id` was given — the fake's
    /// de-duplication table.
    accepted: Vec<(String, String)>,
    next_remote: u32,
}

impl FakeUpload {
    pub fn new() -> Self {
        Self::default()
    }

    /// Script the next answer (consumed before the de-duplication rule).
    pub fn push_answer(&self, report: UploadReport) {
        self.state.borrow_mut().answers.push_back(Ok(report));
    }

    /// Script the next call to fail with `error` (a `PortError`, never an
    /// HTTP answer: the adapter reports every status inside `UploadReport`).
    pub fn push_error(&self, error: PortError) {
        self.state.borrow_mut().answers.push_back(Err(error));
    }

    /// Every call recorded so far, in call order.
    pub fn requests(&self) -> Vec<CapturedUpload> {
        self.state.borrow().requests.clone()
    }

    /// How many times `upload` was called.
    pub fn call_count(&self) -> usize {
        self.state.borrow().requests.len()
    }
}

impl UploadPort for FakeUpload {
    fn upload(&self, request: &UploadRequest) -> Result<UploadReport, PortError> {
        let mut state = self.state.borrow_mut();
        state.requests.push(CapturedUpload::from(request));
        if let Some(answer) = state.answers.pop_front() {
            return answer;
        }
        if let Some((_, remote_id)) = state
            .accepted
            .iter()
            .find(|(external_id, _)| *external_id == request.external_id)
        {
            return Ok(UploadReport {
                outcome: UploadOutcome::AlreadySynced,
                http_status: Some(200),
                remote_id: Some(remote_id.clone()),
                retry_after_s: None,
                error_text: None,
            });
        }
        state.next_remote += 1;
        let remote_id = format!("i{}", 55_750_000 + state.next_remote);
        state
            .accepted
            .push((request.external_id.clone(), remote_id.clone()));
        Ok(UploadReport {
            outcome: UploadOutcome::Uploaded,
            http_status: Some(201),
            remote_id: Some(remote_id),
            retry_after_s: None,
            error_text: None,
        })
    }
}

/// One activity read as [`FakeRemoteActivity`] recorded it (BE-65, SYNC-05).
///
/// `api_key` is the [`Secret`] the request carried: its `Debug` prints
/// `Secret(••••)`, so a failing assertion never echoes the key.
#[derive(Clone)]
pub struct CapturedActivityRead {
    pub destination: SyncDestination,
    pub remote_id: String,
    pub api_key: Secret,
}

impl fmt::Debug for CapturedActivityRead {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CapturedActivityRead")
            .field("destination", &self.destination)
            .field("remote_id", &self.remote_id)
            .field("api_key", &self.api_key)
            .finish()
    }
}

/// In-memory [`RemoteActivityPort`] double (BE-65, SYNC-05).
///
/// Scripted answers (activities or `PortError`s) are consumed in order; with
/// no script left the read answers `exists: true` with every field `None` — no
/// fact differs, so an unscripted read never invents a conflict. Every call is
/// recorded: a switch that is off leaves [`FakeRemoteActivity::call_count`] at
/// zero.
#[derive(Default)]
pub struct FakeRemoteActivity {
    state: RefCell<RemoteState>,
}

#[derive(Default)]
struct RemoteState {
    requests: Vec<CapturedActivityRead>,
    answers: VecDeque<Result<RemoteActivity, PortError>>,
}

impl FakeRemoteActivity {
    pub fn new() -> Self {
        Self::default()
    }

    /// Script the next activity answer (consumed before the default).
    pub fn push_activity(&self, activity: RemoteActivity) {
        self.state.borrow_mut().answers.push_back(Ok(activity));
    }

    /// Script the next read to fail with `error` (e.g. `PortError::RemoteRead`).
    pub fn push_error(&self, error: PortError) {
        self.state.borrow_mut().answers.push_back(Err(error));
    }

    /// Every read recorded so far, in call order.
    pub fn requests(&self) -> Vec<CapturedActivityRead> {
        self.state.borrow().requests.clone()
    }

    /// How many times `fetch_activity` was called.
    pub fn call_count(&self) -> usize {
        self.state.borrow().requests.len()
    }

    /// The most recent read, if any.
    pub fn last_request(&self) -> Option<CapturedActivityRead> {
        self.state.borrow().requests.last().cloned()
    }
}

impl RemoteActivityPort for FakeRemoteActivity {
    fn fetch_activity(&self, request: &ActivityRequest) -> Result<RemoteActivity, PortError> {
        let mut state = self.state.borrow_mut();
        state.requests.push(CapturedActivityRead {
            destination: request.destination,
            remote_id: request.remote_id.clone(),
            api_key: request.api_key.clone(),
        });
        if let Some(answer) = state.answers.pop_front() {
            return answer;
        }
        Ok(RemoteActivity {
            exists: true,
            name: None,
            start_epoch_ms: None,
            duration_ms: None,
        })
    }
}

/// One credential probe as [`FakeCredentialProbe`] recorded it (Operator
/// finding V17-3, 2026-12-25).
///
/// `api_key` is the [`Secret`] the request carried: its `Debug` prints
/// `Secret(••••)`, so a failing assertion never echoes the key.
#[derive(Clone)]
pub struct CapturedProbe {
    pub destination: SyncDestination,
    pub api_key: Secret,
}

impl fmt::Debug for CapturedProbe {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CapturedProbe")
            .field("destination", &self.destination)
            .field("api_key", &self.api_key)
            .finish()
    }
}

/// In-memory [`CredentialProbePort`] double (Operator finding V17-3,
/// 2026-12-25).
///
/// Scripted answers (reports or `PortError`s) are consumed in order; with no
/// script left the probe answers `Accepted` with HTTP 200 — an unscripted
/// probe never invents a failure. Every call is recorded: a path that does not
/// probe (a key that was not saved, a switch off) leaves
/// [`FakeCredentialProbe::call_count`] at zero.
#[derive(Default)]
pub struct FakeCredentialProbe {
    state: RefCell<ProbeState>,
}

#[derive(Default)]
struct ProbeState {
    requests: Vec<CapturedProbe>,
    answers: VecDeque<Result<CredentialProbeReport, PortError>>,
}

impl FakeCredentialProbe {
    pub fn new() -> Self {
        Self::default()
    }

    /// Script the next probe answer (consumed before the default).
    pub fn push_report(&self, report: CredentialProbeReport) {
        self.state.borrow_mut().answers.push_back(Ok(report));
    }

    /// Script the next probe to fail with `error` (a `PortError`, never an
    /// HTTP answer: the adapter reports every status inside the report).
    pub fn push_error(&self, error: PortError) {
        self.state.borrow_mut().answers.push_back(Err(error));
    }

    /// Every probe recorded so far, in call order.
    pub fn requests(&self) -> Vec<CapturedProbe> {
        self.state.borrow().requests.clone()
    }

    /// How many times `probe_credential` was called.
    pub fn call_count(&self) -> usize {
        self.state.borrow().requests.len()
    }

    /// The most recent probe, if any.
    pub fn last_request(&self) -> Option<CapturedProbe> {
        self.state.borrow().requests.last().cloned()
    }
}

impl CredentialProbePort for FakeCredentialProbe {
    fn probe_credential(
        &self,
        request: &CredentialProbeRequest,
    ) -> Result<CredentialProbeReport, PortError> {
        let mut state = self.state.borrow_mut();
        state.requests.push(CapturedProbe {
            destination: request.destination,
            api_key: request.api_key.clone(),
        });
        if let Some(answer) = state.answers.pop_front() {
            return answer;
        }
        Ok(CredentialProbeReport {
            outcome: CredentialProbeOutcome::Accepted,
            http_status: Some(200),
            error_text: None,
        })
    }
}

/// One ride-file render as [`FakeRideFile`] recorded it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedRender {
    pub model: ExportModel,
    pub format: ExportFormat,
    pub bytes: Vec<u8>,
}

/// In-memory [`RideFilePort`] double (BE-56).
///
/// Renders deterministic bytes ([`FakeRideFile::rendered_bytes`]) for the
/// model and format it is asked for and records the call; `fail_next` scripts
/// one failure. The bytes are a stand-in for the FIT writer (which lives in
/// `sb-adapter-export`): what the test proves is that the uploaded bytes are
/// the render of `ride_export(record)` in `ExportFormat::Fit`.
#[derive(Default)]
pub struct FakeRideFile {
    state: RefCell<RideFileState>,
}

#[derive(Default)]
struct RideFileState {
    renders: Vec<RecordedRender>,
    fail_next: Option<PortError>,
}

impl FakeRideFile {
    pub fn new() -> Self {
        Self::default()
    }

    /// Script one failure consumed by the next `render` call.
    pub fn fail_next(&self, error: PortError) {
        self.state.borrow_mut().fail_next = Some(error);
    }

    /// Every render in call order.
    pub fn renders(&self) -> Vec<RecordedRender> {
        self.state.borrow().renders.clone()
    }

    /// How many times `render` was called.
    pub fn call_count(&self) -> usize {
        self.state.borrow().renders.len()
    }

    /// The deterministic bytes this double renders for `model` in `format`.
    pub fn rendered_bytes(model: &ExportModel, format: ExportFormat) -> Vec<u8> {
        format!(
            "fake-ride-file:{}:{}:{}",
            model.ride_id,
            format.word(),
            model.sample_count
        )
        .into_bytes()
    }
}

impl RideFilePort for FakeRideFile {
    fn render(&self, model: &ExportModel, format: ExportFormat) -> Result<Vec<u8>, PortError> {
        let mut state = self.state.borrow_mut();
        if let Some(error) = state.fail_next.take() {
            return Err(error);
        }
        let bytes = Self::rendered_bytes(model, format);
        state.renders.push(RecordedRender {
            model: model.clone(),
            format,
            bytes: bytes.clone(),
        });
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_domain::RideId;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    #[test]
    fn the_panicking_upload_double_counts_the_call_then_panics_without_the_key() {
        let upload = PanickingUpload::new();
        assert_eq!(upload.call_count(), 0);
        let request = UploadRequest {
            destination: SyncDestination::Intervals,
            ride_id: RideId::new("ride-offline-0").unwrap(),
            external_id: "statsbiker:ride-offline-0".to_string(),
            file_name: "ride.fit".to_string(),
            fit_bytes: b"FIT".to_vec(),
            fields: sb_ports::UploadFields {
                name: Some("Free ride".to_string()),
                ..sb_ports::UploadFields::default()
            },
            api_key: Secret::new("test-key-not-real"),
        };
        let failure = catch_unwind(AssertUnwindSafe(|| upload.upload(&request)))
            .expect_err("the double panics instead of uploading");
        let message = failure
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| {
                failure
                    .downcast_ref::<&str>()
                    .map(|text| (*text).to_string())
            })
            .unwrap_or_default();
        assert!(message.contains("PLT-05"), "{message}");
        assert!(!message.contains("test-key-not-real"), "{message}");
        assert_eq!(upload.call_count(), 1);
    }
}
