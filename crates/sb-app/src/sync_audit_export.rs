//! The sync audit log export (UI-39, SYNC-07).
//!
//! The audit view's `Export log` writes the append-only log as plain text
//! through the connection-log writer's shape: the rendering lives in
//! `sb-adapter-export::sync_audit` and the atomic file write in
//! `sb-adapter-export::write_export_file`. Two pure pieces live here:
//!
//! * [`sync_audit_suggested_file_name`] — the save dialog's default name
//!   `YYYY-MM-DD_HHMM_sync-audit-log.txt`, computed in the core from the
//!   caller's local [`ExportStamp`] (the shell edge formats the wall-clock
//!   instant, as for `export_preview` and the connection log);
//! * [`read_sync_audit_for_export`] — the export's read of the audit rows:
//!   every row, or only one ride's when a ride id is given. An unknown ride
//!   id is the domain's loud refusal; a ride with no audit row answers an
//!   empty list, never an error.
//!
//! Nothing here touches a file, a path or a clock; the audit rows carry no
//! credential (D-V4-12) and the export never adds one.

use sb_domain::{ExportStamp, RideId};
use sb_ports::{SyncAuditLog, SyncQueuePort};

use crate::error::AppError;

/// The stem of the audit log export's suggested file name: `sync-audit-log`.
const SYNC_AUDIT_LOG_STEM: &str = "sync-audit-log";

/// The extension of the audit log export: plain text (`txt`, like the
/// connection log's text export).
const SYNC_AUDIT_LOG_EXTENSION: &str = "txt";

/// The save dialog's default file name for an audit log export (UI-39):
/// `YYYY-MM-DD_HHMM_sync-audit-log.txt` from the caller's local stamp.
pub fn sync_audit_suggested_file_name(stamp: ExportStamp) -> String {
    format!("{stamp}_{SYNC_AUDIT_LOG_STEM}.{SYNC_AUDIT_LOG_EXTENSION}")
}

/// Read the audit rows for an export (UI-39, SYNC-07): every row, or only
/// one ride's when `ride_id` is given. An unknown ride id is the domain's
/// loud refusal; a ride with no audit row answers an empty list.
pub fn read_sync_audit_for_export(
    queue: &dyn SyncQueuePort,
    ride_id: Option<&str>,
) -> Result<SyncAuditLog, AppError> {
    let ride = ride_id.map(RideId::new).transpose()?;
    Ok(queue.audit_read(ride.as_ref())?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_domain::CalendarDate;
    use sb_testkit::InMemorySyncQueue;

    fn stamp() -> ExportStamp {
        ExportStamp::new(CalendarDate::new(2026, 12, 16).unwrap(), 18, 0).unwrap()
    }

    #[test]
    fn the_suggested_name_is_the_stamp_and_the_audit_log_stem() {
        assert_eq!(
            sync_audit_suggested_file_name(stamp()),
            "2026-12-16_1800_sync-audit-log.txt"
        );
    }

    #[test]
    fn the_export_read_answers_every_row_or_one_rides_rows() {
        let mut queue = InMemorySyncQueue::default();
        assert!(
            read_sync_audit_for_export(&queue, None)
                .unwrap()
                .entries
                .is_empty()
        );
        let ride = RideId::new("ride-7f3a").unwrap();
        let entry = |ride_id: Option<RideId>, at_ms: i64| sb_ports::SyncAuditEntry {
            ride_id,
            at_ms,
            destination: sb_ports::SyncDestination::Intervals,
            category: "rideUpload".to_owned(),
            event: "upload".to_owned(),
            outcome: "uploaded".to_owned(),
            http_status: Some(201),
            error_text: None,
            actor: sb_ports::SyncActor::Automatic,
        };
        queue
            .audit_append(&entry(Some(ride), 1_000))
            .expect("audit row");
        queue.audit_append(&entry(None, 2_000)).expect("audit row");
        let all = read_sync_audit_for_export(&queue, None).unwrap();
        assert_eq!(all.entries.len(), 2);
        assert_eq!(all.total_count, 2);
        let one = read_sync_audit_for_export(&queue, Some("ride-7f3a")).unwrap();
        assert_eq!(one.entries.len(), 1);
        assert_eq!(one.entries[0].at_ms, 1_000);
        assert_eq!(one.total_count, 2);
    }

    #[test]
    fn an_unknown_ride_id_is_refused_loudly() {
        let queue = InMemorySyncQueue::default();
        assert!(read_sync_audit_for_export(&queue, Some("  ")).is_err());
    }
}
