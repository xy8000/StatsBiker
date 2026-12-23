//! Sync audit log plain-text export (UI-39, SYNC-07): the append-only sync
//! audit rows rendered as text readable without tooling, in the
//! connection-log writer's shape (`connection_log::to_text`).
//!
//! # Format
//!
//! ```text
//! # statsbiker sync audit log v1
//! # entries 2
//! <at_ms><TAB><destination><TAB><category><TAB><event><TAB><outcome><TAB><http_status><TAB><actor><TAB><error_text>
//! ```
//!
//! Lines starting with `#` are comments. Each entry is one tab-separated line
//! holding the epoch milliseconds, the destination, category, event and
//! outcome words, the HTTP status (empty when the attempt never reached the
//! server), the actor (`automatic` or `manual` — the manual actor is a
//! distinct word, SYNC-07) and the error text (empty when none). A backslash,
//! tab, newline or carriage return inside any value is escaped with a
//! backslash (`\\`, `\\t`, `\\n`, `\\r`), so one entry is always exactly one line.
//! The rows carry no credential (D-V4-12).

use sb_domain::RideId;
use sb_ports::SyncAuditEntry;

/// The version line of the plain-text sync audit log export.
pub const SYNC_AUDIT_EXPORT_VERSION: u32 = 1;

/// Render the sync audit rows as plain text: the comment header (version,
/// optional ride id, row count) and one escaped tab-separated line per row in
/// log order.
pub fn export_sync_audit_log(ride: Option<&RideId>, entries: &[SyncAuditEntry]) -> String {
    let mut out = format!("# statsbiker sync audit log v{SYNC_AUDIT_EXPORT_VERSION}\n");
    if let Some(ride) = ride {
        out.push_str("# ride ");
        out.push_str(&escape(ride.as_str()));
        out.push('\n');
    }
    out.push_str(&format!("# entries {}\n", entries.len()));
    for entry in entries {
        let fields = [
            entry.at_ms.to_string(),
            entry.destination.word().to_owned(),
            entry.category.clone(),
            entry.event.clone(),
            entry.outcome.clone(),
            entry
                .http_status
                .map(|status| status.to_string())
                .unwrap_or_default(),
            entry.actor.word().to_owned(),
            entry.error_text.clone().unwrap_or_default(),
        ];
        out.push_str(&fields.map(|field| escape(&field)).join("\t"));
        out.push('\n');
    }
    out
}

/// Escape a value so one entry stays one line: backslash, tab, newline and
/// carriage return (spaces stay verbatim, as in the connection-log export).
fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::{SyncActor, SyncDestination};

    fn entry(
        at_ms: i64,
        actor: SyncActor,
        http_status: Option<u16>,
        error: Option<&str>,
    ) -> SyncAuditEntry {
        SyncAuditEntry {
            ride_id: RideId::new("ride-7f3a").ok(),
            at_ms,
            destination: SyncDestination::Intervals,
            category: "rideUpload".to_owned(),
            event: "upload".to_owned(),
            outcome: "failed".to_owned(),
            http_status,
            error_text: error.map(str::to_owned),
            actor,
        }
    }

    #[test]
    fn the_header_names_the_version_and_the_row_count() {
        let text = export_sync_audit_log(None, &[]);
        assert_eq!(text, "# statsbiker sync audit log v1\n# entries 0\n");
    }

    #[test]
    fn a_ride_export_names_the_ride_in_the_header() {
        let ride = RideId::new("ride-7f3a").unwrap();
        let text = export_sync_audit_log(Some(&ride), &[]);
        assert_eq!(
            text,
            "# statsbiker sync audit log v1\n# ride ride-7f3a\n# entries 0\n"
        );
    }

    #[test]
    fn each_row_is_one_escaped_tab_separated_line_in_log_order() {
        let entries = [
            entry(1_000, SyncActor::Manual, Some(201), None),
            entry(2_000, SyncActor::Automatic, None, Some("429\ttoo\nmany")),
        ];
        let text = export_sync_audit_log(None, &entries);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[0..3],
            [
                "# statsbiker sync audit log v1",
                "# entries 2",
                "1000\tintervals\trideUpload\tupload\tfailed\t201\tmanual\t"
            ]
        );
        assert_eq!(
            lines[3],
            "2000\tintervals\trideUpload\tupload\tfailed\t\tautomatic\t429\\ttoo\\nmany"
        );
        assert_eq!(lines.len(), 4);
    }

    #[test]
    fn a_backslash_and_a_carriage_return_are_escaped() {
        let text =
            export_sync_audit_log(None, &[entry(1, SyncActor::Manual, None, Some("a\\b\rc"))]);
        assert!(text.ends_with("\tmanual\ta\\\\b\\rc\n"));
    }
}
