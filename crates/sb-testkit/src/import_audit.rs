//! The import audit/watermark double and the shared `ImportAuditPort` contract
//! (BE-83, SYNC-10).
//!
//! [`import_audit_port_contract`] is the suite every adapter runs against its
//! real store (the SQLite adapter calls it from
//! `tests/import_audit_sqlite.rs`); the test at the bottom runs the same suite
//! against [`InMemoryImportAudit`], so the double and the adapter cannot drift
//! apart without failing a test.

use std::collections::HashMap;

use sb_domain::{IMPORT_DUPLICATE_SAME_ID, IMPORT_EVENT_ACTIVITY, RideId};
use sb_ports::{
    ImportAuditEntry, ImportAuditLog, ImportAuditOutcome, ImportAuditPort, PortError, SyncActor,
    SyncDestination,
};

/// In-memory `ImportAuditPort` double: an append-only row list and one
/// watermark per pull-only destination, with no I/O.
#[derive(Debug, Clone, Default)]
pub struct InMemoryImportAudit {
    entries: Vec<ImportAuditEntry>,
    watermarks: HashMap<SyncDestination, i64>,
}

impl InMemoryImportAudit {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ImportAuditPort for InMemoryImportAudit {
    fn append_import_audit(&mut self, entry: &ImportAuditEntry) -> Result<(), PortError> {
        if entry.destination.is_outbound() {
            return Err(PortError::Store(format!(
                "{} is an outbound destination and has no import audit (BE-83)",
                entry.destination.word()
            )));
        }
        if entry.outcome == ImportAuditOutcome::Duplicate && entry.detail.is_none() {
            return Err(PortError::Store(
                "a duplicate import audit row names its rule (BE-83)".to_string(),
            ));
        }
        self.entries.push(entry.clone());
        Ok(())
    }

    fn import_audit(&self) -> Result<ImportAuditLog, PortError> {
        Ok(ImportAuditLog {
            total_count: self.entries.len() as u32,
            entries: self.entries.clone(),
        })
    }

    fn import_watermark(&self, destination: SyncDestination) -> Result<Option<i64>, PortError> {
        if destination.is_outbound() {
            return Err(PortError::Store(format!(
                "{} is an outbound destination and has no import watermark (BE-83)",
                destination.word()
            )));
        }
        Ok(self.watermarks.get(&destination).copied())
    }

    fn record_import_run(
        &mut self,
        destination: SyncDestination,
        last_activity_started_at_epoch_ms: i64,
        _at_ms: i64,
    ) -> Result<(), PortError> {
        if destination.is_outbound() {
            return Err(PortError::Store(format!(
                "{} is an outbound destination and has no import watermark (BE-83)",
                destination.word()
            )));
        }
        let stored = self
            .watermarks
            .entry(destination)
            .or_insert(last_activity_started_at_epoch_ms);
        *stored = (*stored).max(last_activity_started_at_epoch_ms);
        Ok(())
    }
}

/// One audit row of the contract fixtures.
pub fn import_audit_entry(
    activity_id: &str,
    outcome: ImportAuditOutcome,
    ride_id: Option<&str>,
    detail: Option<&str>,
) -> ImportAuditEntry {
    ImportAuditEntry {
        at_ms: 1_000,
        destination: SyncDestination::Garmin,
        activity_id: activity_id.to_string(),
        started_at_epoch_ms: Some(1_767_000_000_000),
        ride_id: ride_id.map(|id| RideId::new(id).expect("a valid ride id")),
        event: IMPORT_EVENT_ACTIVITY.to_string(),
        outcome,
        detail: detail.map(str::to_string),
        actor: SyncActor::Automatic,
    }
}

/// The `ImportAuditPort` contract (BE-83, SYNC-10).
///
/// `fresh` returns a new store in its fresh-install state — for the adapter, a
/// new database file; for the testkit, an empty [`InMemoryImportAudit`].
pub fn import_audit_port_contract(mut fresh: impl FnMut() -> Box<dyn ImportAuditPort>) {
    // 1. A fresh store reads an empty log and no watermark.
    {
        let port = fresh();
        let log = port.import_audit().expect("a fresh store reads its log");
        assert!(log.entries.is_empty(), "no audit row at first run");
        assert_eq!(log.total_count, 0);
        assert_eq!(
            port.import_watermark(SyncDestination::Garmin)
                .expect("a fresh store reads its watermark"),
            None,
            "no import has completed yet"
        );
    }

    // 2. One row per outcome round-trips in append order, and the count
    //    follows.
    {
        let mut port = fresh();
        let rows = vec![
            import_audit_entry(
                "1234567890",
                ImportAuditOutcome::Imported,
                Some("import-garmin-1234567890"),
                None,
            ),
            import_audit_entry(
                "1234567891",
                ImportAuditOutcome::Duplicate,
                Some("import-garmin-1234567891"),
                Some(IMPORT_DUPLICATE_SAME_ID),
            ),
            import_audit_entry(
                "1234567892",
                ImportAuditOutcome::Unparsable,
                None,
                Some("bad fit"),
            ),
            import_audit_entry("1234567893", ImportAuditOutcome::Failed, None, None),
        ];
        for row in &rows {
            port.append_import_audit(row).expect("append an audit row");
        }
        let log = port.import_audit().expect("read the log back");
        assert_eq!(log.entries, rows, "append order, every field kept");
        assert_eq!(log.total_count, 4);
    }

    // 3. The watermark moves forward and a later run replaces it; a smaller
    //    instant never moves it back.
    {
        let mut port = fresh();
        port.record_import_run(SyncDestination::Garmin, 1_767_000_006_000, 5_000)
            .expect("store the watermark");
        assert_eq!(
            port.import_watermark(SyncDestination::Garmin).unwrap(),
            Some(1_767_000_006_000)
        );
        port.record_import_run(SyncDestination::Garmin, 1_767_000_009_000, 6_000)
            .expect("move the watermark on");
        assert_eq!(
            port.import_watermark(SyncDestination::Garmin).unwrap(),
            Some(1_767_000_009_000)
        );
        port.record_import_run(SyncDestination::Garmin, 1_767_000_001_000, 7_000)
            .expect("an older instant is accepted");
        assert_eq!(
            port.import_watermark(SyncDestination::Garmin).unwrap(),
            Some(1_767_000_009_000),
            "the watermark only ever moves forward"
        );
    }

    // 4. The log and the watermark belong to the pull-only source: an outbound
    //    destination is a loud refusal on both reads and writes.
    {
        let mut port = fresh();
        let err = port
            .import_watermark(SyncDestination::Intervals)
            .expect_err("intervals has no import watermark");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
        let err = port
            .record_import_run(SyncDestination::Intervals, 1_000, 2_000)
            .expect_err("intervals has no import run to record");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        let mut row = import_audit_entry("1", ImportAuditOutcome::Imported, None, None);
        row.destination = SyncDestination::Strava;
        let err = port
            .append_import_audit(&row)
            .expect_err("strava has no import audit");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_memory_import_audit_passes_the_port_contract() {
        import_audit_port_contract(|| Box::new(InMemoryImportAudit::new()));
    }
}
