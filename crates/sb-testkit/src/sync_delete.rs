//! The remote-delete double (SYNC-13, Q48 = c, issue 417).
//!
//! [`FakeRemoteDelete`] implements [`RemoteDeletePort`] in memory: it records
//! every [`ActivityRequest`] and answers from a scripted queue or, when the
//! queue is empty, with `Deleted` (HTTP 200). A use-case test can therefore
//! prove the call path, the remote id and the credential without a network,
//! and count the calls a default local delete must not make.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::fmt;

use sb_ports::{
    ActivityRequest, PortError, RemoteDeleteOutcome, RemoteDeletePort, RemoteDeleteReport, Secret,
    SyncDestination,
};

/// One remote delete call as [`FakeRemoteDelete`] recorded it.
///
/// `api_key` is the [`Secret`] the request carried: its `Debug` prints
/// `Secret(••••)`, so a failing assertion never echoes the key.
#[derive(Clone)]
pub struct CapturedRemoteDelete {
    pub destination: SyncDestination,
    pub remote_id: String,
    pub api_key: Secret,
}

impl fmt::Debug for CapturedRemoteDelete {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CapturedRemoteDelete")
            .field("destination", &self.destination)
            .field("remote_id", &self.remote_id)
            .field("api_key", &self.api_key)
            .finish()
    }
}

impl From<&ActivityRequest> for CapturedRemoteDelete {
    fn from(request: &ActivityRequest) -> Self {
        Self {
            destination: request.destination,
            remote_id: request.remote_id.clone(),
            api_key: request.api_key.clone(),
        }
    }
}

/// In-memory [`RemoteDeletePort`] double (SYNC-13, Q48 = c).
///
/// Scripted answers are consumed in order; with no script left the call
/// answers `Deleted` with HTTP 200 — the destination's normal delete answer.
/// Every call is recorded, so a default local delete asserts a zero call
/// count and a refused request asserts it made no call at all.
#[derive(Default)]
pub struct FakeRemoteDelete {
    state: RefCell<RemoteDeleteState>,
}

#[derive(Default)]
struct RemoteDeleteState {
    scripted: VecDeque<Result<RemoteDeleteReport, PortError>>,
    calls: Vec<CapturedRemoteDelete>,
}

impl FakeRemoteDelete {
    /// A fresh double with an empty script (every call answers `Deleted`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Append one scripted answer (a report or a [`PortError`]).
    pub fn script(&self, answer: Result<RemoteDeleteReport, PortError>) {
        self.state.borrow_mut().scripted.push_back(answer);
    }

    /// Script one outcome with its HTTP status and the redacted error line.
    pub fn script_outcome(
        &self,
        outcome: RemoteDeleteOutcome,
        http_status: Option<u16>,
        error_text: Option<&str>,
    ) {
        self.script(Ok(RemoteDeleteReport {
            outcome,
            http_status,
            error_text: error_text.map(str::to_string),
        }));
    }

    /// Script a `PortError` answer (a request the adapter could not attempt).
    pub fn script_error(&self, error: PortError) {
        self.script(Err(error));
    }

    /// How many `delete_activity` calls this double answered.
    pub fn call_count(&self) -> usize {
        self.state.borrow().calls.len()
    }

    /// Every recorded call, in call order.
    pub fn requests(&self) -> Vec<CapturedRemoteDelete> {
        self.state.borrow().calls.clone()
    }

    /// The last recorded call, if any.
    pub fn last_request(&self) -> Option<CapturedRemoteDelete> {
        self.state.borrow().calls.last().cloned()
    }

    /// The destinations called, in call order.
    pub fn destinations(&self) -> Vec<SyncDestination> {
        self.state
            .borrow()
            .calls
            .iter()
            .map(|call| call.destination)
            .collect()
    }

    /// How many scripted answers were never consumed.
    pub fn answers_remaining(&self) -> usize {
        self.state.borrow().scripted.len()
    }
}

impl RemoteDeletePort for FakeRemoteDelete {
    fn delete_activity(&self, request: &ActivityRequest) -> Result<RemoteDeleteReport, PortError> {
        let mut state = self.state.borrow_mut();
        state.calls.push(CapturedRemoteDelete::from(request));
        match state.scripted.pop_front() {
            Some(answer) => answer,
            None => Ok(RemoteDeleteReport {
                outcome: RemoteDeleteOutcome::Deleted,
                http_status: Some(200),
                error_text: None,
            }),
        }
    }
}
