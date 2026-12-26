//! The SQLite import audit and watermark adapter (BE-83, SYNC-10).
//!
//! Writes and reads the two tables migration 33 created:
//!
//! * `import_audit` — the append-only log of one row per activity a run
//!   pulled. Both triggers refuse every UPDATE and DELETE (ADR-0023); the row
//!   carries the source activity id, the activity's own start, the ride it
//!   became (or `NULL`), the event word `activity` and what became of it —
//!   `imported`, `duplicate` (its detail names the DATA-07 rule),
//!   `unparsable` or `failed` — and its actor (`automatic` / `manual`). The
//!   detail is the core's redacted reason line; no column can hold a
//!   credential.
//! * `import_state` — the watermark: the newest activity start a completed
//!   run listed (the `since` of the next listing) and when it ran. The
//!   watermark only ever moves forward: a later run replaces the instant with
//!   the later one.
//!
//! A stored word outside the vocabulary, a row whose outcome is `duplicate`
//! without a detail, or a table row that breaks the CHECKs is a loud,
//! permanent [`PortError::Store`], never a silent default (PLT-09).

use rusqlite::{OptionalExtension, Row, params};
use sb_domain::{IMPORT_DUPLICATE_SAME_ID, IMPORT_DUPLICATE_SAME_START_AND_DEVICES, RideId};
use sb_ports::{
    ImportAuditEntry, ImportAuditLog, ImportAuditOutcome, ImportAuditPort, PortError, SyncActor,
    SyncDestination,
};

use crate::db::{SqliteStore, db_error};

const INSERT_AUDIT_ROW: &str = "INSERT INTO import_audit \
     (at_ms, destination, activity_id, started_at_epoch_ms, ride_id, event, outcome, detail, actor) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)";

const SELECT_AUDIT_ALL: &str = "SELECT at_ms, destination, activity_id, started_at_epoch_ms, \
     ride_id, event, outcome, detail, actor FROM import_audit ORDER BY id ASC";

const SELECT_WATERMARK: &str =
    "SELECT last_activity_started_at_ms FROM import_state WHERE destination = ?1";

const UPSERT_WATERMARK: &str = "INSERT INTO import_state \
     (destination, last_activity_started_at_ms, last_run_at_ms) VALUES (?1, ?2, ?3) \
     ON CONFLICT(destination) DO UPDATE SET \
     last_activity_started_at_ms = MAX(import_state.last_activity_started_at_ms, excluded.last_activity_started_at_ms), \
     last_run_at_ms = excluded.last_run_at_ms";

impl ImportAuditPort for SqliteStore {
    fn append_import_audit(&mut self, entry: &ImportAuditEntry) -> Result<(), PortError> {
        validate_entry(entry)?;
        let tx = self.conn_mut().transaction().map_err(db_error)?;
        tx.execute(
            INSERT_AUDIT_ROW,
            params![
                entry.at_ms,
                entry.destination.word(),
                entry.activity_id,
                entry.started_at_epoch_ms,
                entry.ride_id.as_ref().map(sb_domain::RideId::as_str),
                entry.event,
                entry.outcome.word(),
                entry.detail,
                entry.actor.word(),
            ],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn import_audit(&self) -> Result<ImportAuditLog, PortError> {
        let total: i64 = self
            .conn()
            .query_row("SELECT COUNT(*) FROM import_audit", [], |row| row.get(0))
            .map_err(db_error)?;
        let total_count =
            u32::try_from(total).map_err(|_| corrupt("import_audit count", "count"))?;
        let mut stmt = self.conn().prepare(SELECT_AUDIT_ALL).map_err(db_error)?;
        let rows = stmt.query_map([], read_audit_row).map_err(db_error)?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(audit_row_to_entry(row.map_err(db_error)?)?);
        }
        Ok(ImportAuditLog {
            entries,
            total_count,
        })
    }

    fn import_watermark(&self, destination: SyncDestination) -> Result<Option<i64>, PortError> {
        require_pull_source(destination)?;
        self.conn()
            .query_row(SELECT_WATERMARK, params![destination.word()], |row| {
                row.get::<_, i64>(0)
            })
            .optional()
            .map_err(db_error)
    }

    fn record_import_run(
        &mut self,
        destination: SyncDestination,
        last_activity_started_at_epoch_ms: i64,
        at_ms: i64,
    ) -> Result<(), PortError> {
        require_pull_source(destination)?;
        let tx = self.conn_mut().transaction().map_err(db_error)?;
        tx.execute(
            UPSERT_WATERMARK,
            params![destination.word(), last_activity_started_at_epoch_ms, at_ms],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }
}

/// The import log and watermark belong to the pull-only source: a write for an
/// outbound upload destination is a loud, permanent refusal.
fn require_pull_source(destination: SyncDestination) -> Result<(), PortError> {
    if destination.is_outbound() {
        return Err(PortError::Store(format!(
            "{} is an outbound upload destination and has no import audit or watermark (BE-83)",
            destination.word()
        )));
    }
    Ok(())
}

/// The invariants of one audit row the table's CHECKs also state, refused
/// before the insert so the error names the field: the destination is the
/// pull-only source, the activity id is non-empty, the event is `activity`
/// and a `duplicate` row names its rule.
fn validate_entry(entry: &ImportAuditEntry) -> Result<(), PortError> {
    require_pull_source(entry.destination)?;
    if entry.activity_id.trim().is_empty() {
        return Err(PortError::Store(
            "import_audit.activity_id: the source activity id is empty".to_string(),
        ));
    }
    if entry.event != sb_domain::IMPORT_EVENT_ACTIVITY {
        return Err(PortError::Store(format!(
            "import_audit.event: {:?} is not the activity event word",
            entry.event
        )));
    }
    if entry.outcome == ImportAuditOutcome::Duplicate {
        match entry.detail.as_deref() {
            Some(IMPORT_DUPLICATE_SAME_ID | IMPORT_DUPLICATE_SAME_START_AND_DEVICES) => {}
            other => {
                return Err(PortError::Store(format!(
                    "import_audit.detail: a duplicate row names its rule, got {other:?}"
                )));
            }
        }
    }
    Ok(())
}

/// One raw audit row, before the words are validated.
struct RawAuditRow {
    at_ms: i64,
    destination: String,
    activity_id: String,
    started_at_epoch_ms: Option<i64>,
    ride_id: Option<String>,
    event: String,
    outcome: String,
    detail: Option<String>,
    actor: String,
}

fn read_audit_row(row: &Row<'_>) -> rusqlite::Result<RawAuditRow> {
    Ok(RawAuditRow {
        at_ms: row.get(0)?,
        destination: row.get(1)?,
        activity_id: row.get(2)?,
        started_at_epoch_ms: row.get(3)?,
        ride_id: row.get(4)?,
        event: row.get(5)?,
        outcome: row.get(6)?,
        detail: row.get(7)?,
        actor: row.get(8)?,
    })
}

fn audit_row_to_entry(raw: RawAuditRow) -> Result<ImportAuditEntry, PortError> {
    let destination = SyncDestination::from_word(&raw.destination)?;
    require_pull_source(destination)?;
    let outcome = ImportAuditOutcome::parse(&raw.outcome)
        .ok_or_else(|| corrupt("import_audit.outcome", &raw.outcome))?;
    let actor =
        SyncActor::parse(&raw.actor).ok_or_else(|| corrupt("import_audit.actor", &raw.actor))?;
    let ride_id = match raw.ride_id.as_deref() {
        Some(id) => Some(parse_ride_id(id)?),
        None => None,
    };
    let entry = ImportAuditEntry {
        at_ms: raw.at_ms,
        destination,
        activity_id: raw.activity_id,
        started_at_epoch_ms: raw.started_at_epoch_ms,
        ride_id,
        event: raw.event,
        outcome,
        detail: raw.detail,
        actor,
    };
    validate_entry(&entry)?;
    Ok(entry)
}

fn corrupt(column: &str, value: &str) -> PortError {
    PortError::Store(format!(
        "corrupt {column}: {value:?} is outside the stored vocabulary (BE-83)"
    ))
}

fn parse_ride_id(raw: &str) -> Result<RideId, PortError> {
    RideId::new(raw).map_err(|error| {
        PortError::Store(format!(
            "corrupt import_audit.ride_id: {raw:?} is not a ride id ({error})"
        ))
    })
}
