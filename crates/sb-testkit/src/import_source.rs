//! The `ImportSourcePort` double (BE-83, SYNC-10): a scripted listing and a
//! scripted fetch per call, with the calls recorded so a test can prove that a
//! switch-off run (or a de-duplicated activity) made none.
//!
//! The real adapter is proved against the local fake server
//! (`sb-adapter-sync`'s `tests/garmin_import.rs`): the wire shapes, the ZIP and
//! the FIT decode are the adapter's; here the run's own decisions — the switch
//! and credential prelude, the de-duplication, the audit rows, the watermark
//! and the counters — are proved without a socket or an adapter type.

use std::sync::Mutex;

use sb_domain::ImportFormat;
use sb_ports::{
    ImportActivityReport, ImportActivityRequest, ImportListReport, ImportListRequest,
    ImportSourcePort, PortError,
};

/// One call the run made to the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportSourceCall {
    /// `list_activities` with the `since` instant it carried.
    List {
        /// The `since` of the listing (`None` on a first run).
        since_epoch_ms: Option<i64>,
    },
    /// `fetch_activity` of one activity in one format.
    Fetch {
        /// The source activity id.
        activity_id: String,
        /// The wire format asked for.
        format: ImportFormat,
    },
}

/// The scripted `ImportSourcePort` double.
#[derive(Default)]
pub struct FakeImportSource {
    listings: Mutex<Vec<ImportListReport>>,
    fetches: Mutex<Vec<ImportActivityReport>>,
    calls: Mutex<Vec<ImportSourceCall>>,
}

impl FakeImportSource {
    pub fn new() -> Self {
        Self::default()
    }

    /// Script the answer of the next listing call.
    pub fn script_listing(&self, report: ImportListReport) {
        self.listings.lock().unwrap().push(report);
    }

    /// Script the answer of the next fetch call (in call order: one per
    /// format the run asks for).
    pub fn script_fetch(&self, report: ImportActivityReport) {
        self.fetches.lock().unwrap().push(report);
    }

    /// Every call the run made, in order.
    pub fn calls(&self) -> Vec<ImportSourceCall> {
        self.calls.lock().unwrap().clone()
    }

    /// How many fetch calls the run made.
    pub fn fetch_count(&self) -> usize {
        self.calls()
            .iter()
            .filter(|call| matches!(call, ImportSourceCall::Fetch { .. }))
            .count()
    }

    /// Whether the run made no call at all.
    pub fn made_no_call(&self) -> bool {
        self.calls().is_empty()
    }
}

impl ImportSourcePort for FakeImportSource {
    fn list_activities(&self, request: &ImportListRequest) -> Result<ImportListReport, PortError> {
        self.calls.lock().unwrap().push(ImportSourceCall::List {
            since_epoch_ms: request.since_epoch_ms,
        });
        let mut listings = self.listings.lock().unwrap();
        if listings.is_empty() {
            return Err(PortError::Unavailable(
                "FakeImportSource: the listing was not scripted",
            ));
        }
        Ok(listings.remove(0))
    }

    fn fetch_activity(
        &self,
        request: &ImportActivityRequest,
    ) -> Result<ImportActivityReport, PortError> {
        self.calls.lock().unwrap().push(ImportSourceCall::Fetch {
            activity_id: request.activity_id.clone(),
            format: request.format,
        });
        let mut fetches = self.fetches.lock().unwrap();
        if fetches.is_empty() {
            return Err(PortError::Unavailable(
                "FakeImportSource: the fetch was not scripted",
            ));
        }
        Ok(fetches.remove(0))
    }
}
