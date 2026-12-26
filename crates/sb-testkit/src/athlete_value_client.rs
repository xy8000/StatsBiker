//! The `AthleteValuePort` double (BE-84, SYNC-15, NFR-45): a scripted athlete
//! read and a scripted confirmed-FTP push per call, with every call recorded
//! so a test can prove that an off direction (or an unconfirmed local value)
//! made none.
//!
//! The real adapter is proved against the local fake server
//! (`sb-adapter-sync`'s `tests/athlete_value.rs`): the documented paths, the
//! `recalcHrZones=false` query and the byte-preserving PUT body are the
//! adapter's; here the run's own decisions — the direction and switch prelude,
//! the proposal, the decline identity, the confirmation and the push — are
//! proved without a socket or an adapter type.

use std::sync::Mutex;

use sb_domain::{RemoteAthleteValue, Watt};
use sb_ports::{
    AthleteFtpPushOutcome, AthleteFtpPushReport, AthleteFtpPushRequest, AthleteValuePort,
    AthleteValueRead, AthleteValueReadOutcome, AthleteValueRequest, PortError, SyncDestination,
};

/// One call the run made to the destination's athlete-value client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AthleteValueCall {
    /// `read_athlete_value` of one destination.
    Read {
        /// The destination read.
        destination: SyncDestination,
    },
    /// `push_athlete_ftp` of one destination with the wattage pushed.
    Push {
        /// The destination pushed to.
        destination: SyncDestination,
        /// The confirmed wattage the push carried.
        ftp_w: Watt,
    },
}

/// The scripted `AthleteValuePort` double.
#[derive(Default)]
pub struct FakeAthleteValueClient {
    reads: Mutex<Vec<AthleteValueRead>>,
    pushes: Mutex<Vec<AthleteFtpPushReport>>,
    calls: Mutex<Vec<AthleteValueCall>>,
}

impl FakeAthleteValueClient {
    pub fn new() -> Self {
        Self::default()
    }

    /// Script the answer of the next read: a 200 with the remote value.
    pub fn script_read(&self, ftp_w: u16, power_zones: &[u32], updated_at_ms: Option<i64>) {
        self.script_read_report(AthleteValueRead {
            outcome: AthleteValueReadOutcome::Ok,
            http_status: Some(200),
            value: Some(RemoteAthleteValue {
                ftp_w: Watt::new(ftp_w).unwrap(),
                power_zones: power_zones.to_vec(),
                updated_at_ms,
            }),
            error_text: None,
        });
    }

    /// Script the answer of the next read: a 200 with no ride settings (the
    /// destination exposes no FTP — a "remote deletion").
    pub fn script_read_no_value(&self) {
        self.script_read_report(AthleteValueRead {
            outcome: AthleteValueReadOutcome::Ok,
            http_status: Some(200),
            value: None,
            error_text: None,
        });
    }

    /// Script the answer of the next read: a 401/403 refusal.
    pub fn script_read_auth_rejected(&self) {
        self.script_read_report(AthleteValueRead {
            outcome: AthleteValueReadOutcome::AuthRejected,
            http_status: Some(401),
            value: None,
            error_text: Some("401 Unauthorized: refused".to_string()),
        });
    }

    /// Script the answer of the next read: any other failure.
    pub fn script_read_failed(&self) {
        self.script_read_report(AthleteValueRead {
            outcome: AthleteValueReadOutcome::Failed,
            http_status: Some(503),
            value: None,
            error_text: Some("503 Service Unavailable".to_string()),
        });
    }

    /// Script the exact answer of the next read.
    pub fn script_read_report(&self, report: AthleteValueRead) {
        self.reads.lock().unwrap().push(report);
    }

    /// Script the answer of the next push: the destination took the value.
    pub fn script_pushed(&self) {
        self.script_push_report(AthleteFtpPushReport {
            outcome: AthleteFtpPushOutcome::Pushed,
            http_status: Some(200),
            error_text: None,
        });
    }

    /// Script the answer of the next push: the destination refused the key.
    pub fn script_push_auth_rejected(&self) {
        self.script_push_report(AthleteFtpPushReport {
            outcome: AthleteFtpPushOutcome::AuthRejected,
            http_status: Some(401),
            error_text: Some("401 Unauthorized: refused".to_string()),
        });
    }

    /// Script the answer of the next push: any other failure.
    pub fn script_push_failed(&self) {
        self.script_push_report(AthleteFtpPushReport {
            outcome: AthleteFtpPushOutcome::Failed,
            http_status: Some(503),
            error_text: Some("503 Service Unavailable".to_string()),
        });
    }

    /// Script the exact answer of the next push.
    pub fn script_push_report(&self, report: AthleteFtpPushReport) {
        self.pushes.lock().unwrap().push(report);
    }

    /// Every call, in order.
    pub fn calls(&self) -> Vec<AthleteValueCall> {
        self.calls.lock().unwrap().clone()
    }

    /// How many reads were made.
    pub fn read_count(&self) -> usize {
        self.calls()
            .iter()
            .filter(|call| matches!(call, AthleteValueCall::Read { .. }))
            .count()
    }

    /// How many pushes were made.
    pub fn push_count(&self) -> usize {
        self.calls()
            .iter()
            .filter(|call| matches!(call, AthleteValueCall::Push { .. }))
            .count()
    }

    /// Whether the run made no call at all.
    pub fn made_no_call(&self) -> bool {
        self.calls().is_empty()
    }
}

impl AthleteValuePort for FakeAthleteValueClient {
    fn read_athlete_value(
        &self,
        request: &AthleteValueRequest,
    ) -> Result<AthleteValueRead, PortError> {
        self.calls.lock().unwrap().push(AthleteValueCall::Read {
            destination: request.destination,
        });
        let mut reads = self.reads.lock().unwrap();
        if reads.is_empty() {
            return Err(PortError::Unavailable(
                "FakeAthleteValueClient: the read was not scripted",
            ));
        }
        Ok(reads.remove(0))
    }

    fn push_athlete_ftp(
        &self,
        request: &AthleteFtpPushRequest,
    ) -> Result<AthleteFtpPushReport, PortError> {
        self.calls.lock().unwrap().push(AthleteValueCall::Push {
            destination: request.destination,
            ftp_w: request.ftp_w,
        });
        let mut pushes = self.pushes.lock().unwrap();
        if pushes.is_empty() {
            return Err(PortError::Unavailable(
                "FakeAthleteValueClient: the push was not scripted",
            ));
        }
        Ok(pushes.remove(0))
    }
}
