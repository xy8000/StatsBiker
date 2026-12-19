//! The SQLite duplicate detection and merge adapter (BE-41, DATA-07,
//! Q36 = b).
//!
//! `duplicate_candidates` loads the stored evidence of every finalised ride
//! that is not already merged — start, finalisation time, content hash, device
//! set and raw sample row count — and hands it to the pure rule of
//! [`sb_ports::detect_duplicate_candidates`], so the rule lives in one place
//! and the in-memory double applies the identical rule.
//!
//! `merge_rides` writes one insert-only `ride_merges` row (migration 17) in a
//! transaction after checking that both rides exist and are finalised, that
//! the duplicate is not already merged, that the primary is not itself a
//! duplicate and that the duplicate is not the primary of an existing merge.
//! No ride row is deleted, copied or resampled: both raw logs stay
//! byte-identical and the duplicate remains addressable and exportable by id.
//!
//! The adapter reads no clock: the merge instant arrives as `merged_at_ms`
//! from the `sb-app` use case, which computes it from `ClockPort`.

use rusqlite::{OptionalExtension, params};
use sb_domain::RideId;
use sb_ports::{
    DuplicateCandidate, DuplicateEvidence, DuplicatesPort, PortError, RideMerge,
    detect_duplicate_candidates,
};

use crate::db::{SqliteStore, db_error};

/// Every finalised ride that is not already merged under a primary, with the
/// evidence the detection rule compares: start from the header, content hash
/// from the finalisation index, raw sample row count from `ride_samples`. A
/// tombstoned ride (BE-42) is never a candidate.
const SELECT_DUPLICATE_EVIDENCE: &str = "SELECT f.ride_id, h.started_at_ms, f.content_hash, \
     (SELECT COUNT(*) FROM ride_samples s WHERE s.ride_id = f.ride_id) \
     FROM ride_finalisations f \
     JOIN ride_headers h ON h.ride_id = f.ride_id \
     WHERE NOT EXISTS (SELECT 1 FROM ride_merges m WHERE m.ride_id = f.ride_id) \
     AND NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = f.ride_id) \
     ORDER BY f.ride_id ASC";

/// The recorded device ids of one ride, sorted ascending — the device-id set
/// the `sameStartAndDevices` rule compares.
const SELECT_DEVICE_IDS: &str =
    "SELECT device_id FROM ride_devices WHERE ride_id = ?1 ORDER BY device_id ASC";

const SELECT_FINALISED: &str = "SELECT 1 FROM ride_finalisations WHERE ride_id = ?1";

const SELECT_MERGE_OF: &str = "SELECT merged_into FROM ride_merges WHERE ride_id = ?1";

const SELECT_MERGED_INTO: &str =
    "SELECT ride_id FROM ride_merges WHERE merged_into = ?1 ORDER BY ride_id ASC LIMIT 1";

const INSERT_MERGE: &str =
    "INSERT INTO ride_merges (ride_id, merged_into, merged_at_ms) VALUES (?1, ?2, ?3)";

fn corrupt(column: &str, value: impl std::fmt::Display) -> PortError {
    PortError::Store(format!("corrupt ride duplicates {column}: {value}"))
}

impl DuplicatesPort for SqliteStore {
    fn duplicate_candidates(&self) -> Result<Vec<DuplicateCandidate>, PortError> {
        let mut stmt = self
            .conn()
            .prepare(SELECT_DUPLICATE_EVIDENCE)
            .map_err(db_error)?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            })
            .map_err(db_error)?;
        let mut devices = self.conn().prepare(SELECT_DEVICE_IDS).map_err(db_error)?;
        let mut evidence = Vec::new();
        for row in rows {
            let (ride_id_raw, started, content_hash, sample_count) = row.map_err(db_error)?;
            let ride_id = RideId::new(ride_id_raw.clone())
                .map_err(|_| corrupt("ride_finalisations.ride_id", &ride_id_raw))?;
            let started_at_epoch_ms = u64::try_from(started)
                .map_err(|_| corrupt("ride_headers.started_at_ms", started))?;
            let sample_count = usize::try_from(sample_count)
                .map_err(|_| corrupt("ride_samples.count", sample_count))?;
            let device_ids: Vec<String> = devices
                .query_map(params![ride_id.as_str()], |row| row.get::<_, String>(0))
                .map_err(db_error)?
                .collect::<Result<_, _>>()
                .map_err(db_error)?;
            evidence.push(DuplicateEvidence {
                ride_id,
                started_at_epoch_ms,
                content_hash,
                device_ids,
                sample_count,
            });
        }
        Ok(detect_duplicate_candidates(&evidence))
    }

    fn merge_rides(
        &mut self,
        primary: &RideId,
        duplicate: &RideId,
        merged_at_ms: u64,
    ) -> Result<RideMerge, PortError> {
        if primary == duplicate {
            return Err(PortError::Store(format!(
                "cannot merge ride '{duplicate}' into itself"
            )));
        }
        let merged_at = i64::try_from(merged_at_ms)
            .map_err(|_| corrupt("ride_merges.merged_at_ms", merged_at_ms))?;
        let tx = self.conn_mut().transaction().map_err(db_error)?;
        let is_finalised =
            |tx: &rusqlite::Transaction<'_>, ride: &RideId| -> Result<bool, PortError> {
                let found: Option<i64> = tx
                    .query_row(SELECT_FINALISED, params![ride.as_str()], |row| row.get(0))
                    .optional()
                    .map_err(db_error)?;
                Ok(found.is_some())
            };
        for ride in [primary, duplicate] {
            if !is_finalised(&tx, ride)? {
                return Err(PortError::Store(format!(
                    "ride '{ride}' is not finalised and cannot be merged"
                )));
            }
        }
        let existing: Option<String> = tx
            .query_row(SELECT_MERGE_OF, params![duplicate.as_str()], |row| {
                row.get(0)
            })
            .optional()
            .map_err(db_error)?;
        if let Some(into) = existing {
            return Err(PortError::Store(format!(
                "ride '{duplicate}' is already merged into '{into}'"
            )));
        }
        let existing: Option<String> = tx
            .query_row(SELECT_MERGE_OF, params![primary.as_str()], |row| row.get(0))
            .optional()
            .map_err(db_error)?;
        if let Some(into) = existing {
            return Err(PortError::Store(format!(
                "ride '{primary}' is already merged into '{into}'"
            )));
        }
        let existing: Option<String> = tx
            .query_row(SELECT_MERGED_INTO, params![duplicate.as_str()], |row| {
                row.get(0)
            })
            .optional()
            .map_err(db_error)?;
        if let Some(other) = existing {
            return Err(PortError::Store(format!(
                "ride '{duplicate}' is the primary of an existing merge with '{other}'"
            )));
        }
        tx.execute(
            INSERT_MERGE,
            params![duplicate.as_str(), primary.as_str(), merged_at],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(RideMerge {
            ride_id: duplicate.clone(),
            merged_into: primary.clone(),
            merged_at_ms,
        })
    }
}
