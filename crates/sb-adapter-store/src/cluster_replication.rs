//! The SQLite cluster replication store (CLU-20, CLU-21, CLU-22, PLT-06,
//! PLT-13; `docs/planning/cluster-sync-plan.md` §4.2, §4.3).
//!
//! Four tables (migration 36): `cluster_replication_meta` (one row per
//! replicated record with its HLC, origin device and chain position),
//! `cluster_replication_tombstones`, `cluster_replication_cursors` (per paired
//! peer, `ON DELETE CASCADE` on `cluster_peers`) and
//! `cluster_replication_replaced` (a foreign value replaced a value this
//! device itself wrote).
//!
//! The payloads are canonical JSON bytes the adapter builds itself:
//!
//! * **ride** — the ride in the form of `docs/architecture/full-store-export.md`
//!   §5 (header, devices, device roles, interventions, samples, gaps,
//!   connection log, plan with its blocks, finalisation, HR-zone times); the
//!   remote apply writes the same rows through the restore's `write_ride`;
//! * **setting** — the column value as a JSON value (`ftp_w` → `292`);
//! * **template** — the file bytes of `<data-dir>/workouts/<stem>.json`
//!   unchanged;
//! * **planned** — `{"workoutId":"…","plannedOn":"YYYY-MM-DD"}`; the entity id
//!   is `<workout_id>@<YYYY-MM-DD>` (the set key of plan §6 point 1).
//!
//! Every local write path stamps its record in the same transaction
//! (`record_local_change` through [`SqliteStore::stamp_local_change`]): ride
//! open and every append that changes the stored ride, the settings columns a
//! patch touched, a planned entry, and every delete path (a ride deletion
//! through `RetentionPort::delete_ride`). Template files have no database
//! row: `seed_missing_meta` reconciles them with the meta rows (a file
//! without meta gets the origin stamp, a meta row without a file becomes a
//! tombstone), which is also what stamps every record that existed before
//! migration 36.

use std::collections::BTreeSet;
use std::fs;

use rusqlite::types::Value as SqlValue;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use sb_ports::{
    ApplyOutcome, ChangeOp, ClusterReplicationStorePort, EntityKind, Hlc, KindDigest, LinkRecord,
    PeerCursor, PortError, RepChange, ReplacedValue, ReplicatedRecord, ReplicationState,
    decide_apply, decide_delete,
};
use serde_json::Value;

use crate::db::{SqliteStore, db_error};
use crate::export::export_one_ride;
use crate::link_state::{
    apply_link_record_in, apply_upload_record_in, link_payload, link_record_in, link_records_in,
    link_text, links_to_release_in, present_setting_keys, release_link_destination_in,
    seed_link_records_in, setting_payload, setting_text, upload_parts, upload_payload, upload_text,
    write_setting_payload,
};
use crate::restore::write_ride_payload;
use crate::retention::{DELETE_RIDE_STATEMENTS, INSERT_DELETION};
use crate::templates::{TemplateFolder, is_template_file};

/// The ten `settings` columns that replicate (plan §2 item 1, §6 point 4):
/// `remembered_devices`, `source_priority`, `trainer_gear_watts`,
/// `last_ridden` and `library_seed` describe this device's radios and stay
/// local.
pub const SETTING_COLUMNS: [&str; 10] = [
    "ftp_w",
    "ftp_is_default",
    "start_scale_n",
    "control_mode",
    "audio_countdown",
    "audio_workout_end",
    "audio_notice",
    "max_hr_bpm",
    "max_hr_source",
    "athlete_name",
];

const SELECT_NEXT_SEQ: &str = "SELECT COALESCE(MAX(seq), 0) + 1 FROM \
     (SELECT local_seq AS seq FROM cluster_replication_meta \
      UNION ALL SELECT local_seq AS seq FROM cluster_replication_tombstones)";

fn corrupt(what: &str, value: impl std::fmt::Display) -> PortError {
    PortError::Store(format!("cluster replication: invalid {what} {value}"))
}

fn parse_kind(word: &str) -> Result<EntityKind, PortError> {
    EntityKind::parse(word).ok_or_else(|| corrupt("entity_kind", word))
}

fn parse_state(word: &str) -> Result<ReplicationState, PortError> {
    ReplicationState::parse(word).ok_or_else(|| corrupt("state", word))
}

fn next_seq(conn: &Connection) -> Result<u64, PortError> {
    let seq: i64 = conn
        .query_row(SELECT_NEXT_SEQ, [], |row| row.get(0))
        .map_err(db_error)?;
    u64::try_from(seq).map_err(|_| corrupt("local_seq", seq))
}

fn setting_select(column: &'static str) -> String {
    format!("SELECT {column} FROM settings WHERE id = 1")
}

/// The JSON value of one settings column (`290` for an int flag, `"esp"` for
/// text, `null` for an unset max HR).
pub(crate) fn read_setting_value(
    conn: &Connection,
    column: &'static str,
) -> Result<Option<Value>, PortError> {
    let raw: Option<SqlValue> = conn
        .query_row(&setting_select(column), [], |row| row.get::<_, SqlValue>(0))
        .optional()
        .map_err(db_error)?;
    Ok(raw.map(|value| match value {
        SqlValue::Null => Value::Null,
        SqlValue::Integer(number) => Value::from(number),
        SqlValue::Real(number) => Value::from(number),
        SqlValue::Text(text) => Value::from(text),
        SqlValue::Blob(bytes) => Value::from(String::from_utf8_lossy(&bytes).into_owned()),
    }))
}

/// Apply one JSON value to a settings column raw (never re-stamped).
pub(crate) fn write_setting_value(
    conn: &Connection,
    column: &'static str,
    value: &Value,
) -> Result<(), PortError> {
    let sql = format!("UPDATE settings SET {column} = ?1 WHERE id = 1");
    let changed = match value {
        Value::Null => conn.execute(&sql, params![Option::<String>::None]),
        Value::Bool(flag) => conn.execute(&sql, params![i64::from(*flag)]),
        Value::Number(number) => match number.as_i64() {
            Some(integer) => conn.execute(&sql, params![integer]),
            None => match number.as_f64() {
                Some(real) => conn.execute(&sql, params![real]),
                None => return Err(corrupt("settings value", number)),
            },
        },
        Value::String(text) => conn.execute(&sql, params![text]),
        other => return Err(corrupt("settings value", other)),
    }
    .map_err(db_error)?;
    if changed != 1 {
        return Err(PortError::Store(
            "cluster replication: the settings row is missing".to_string(),
        ));
    }
    Ok(())
}

fn planned_parts(entity_id: &str) -> Option<(String, String)> {
    let (workout_id, planned_on) = entity_id.split_once('@')?;
    if workout_id.trim().is_empty() || planned_on.trim().is_empty() {
        return None;
    }
    Some((workout_id.to_string(), planned_on.to_string()))
}

/// The templates folder beside the database (`<data-dir>/workouts/`), read
/// only — nothing here seeds a starter.
fn template_folder(store: &SqliteStore) -> Option<TemplateFolder> {
    store
        .data_dir()
        .map(TemplateFolder::open_existing_in_data_dir)
}

fn template_path(store: &SqliteStore, stem: &str) -> Option<std::path::PathBuf> {
    let folder = template_folder(store)?;
    Some(folder.dir().join(format!("{stem}.json")))
}

fn template_stems(store: &SqliteStore) -> Vec<String> {
    let Some(folder) = template_folder(store) else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(folder.dir()) else {
        return Vec::new();
    };
    let mut stems: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| is_template_file(path))
        .filter_map(|path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .collect();
    stems.sort();
    stems
}

/// The local record payload of one entity (canonical JSON bytes or the
/// template file bytes); `None` when the record is not in the store.
fn payload_of(
    store: &SqliteStore,
    kind: EntityKind,
    entity_id: &str,
) -> Result<Option<Vec<u8>>, PortError> {
    match kind {
        EntityKind::Ride => Ok(export_one_ride(store.conn(), entity_id)?
            .map(|ride| serde_json::to_vec(&ride))
            .transpose()
            .map_err(|error| corrupt("ride payload", error))?),
        EntityKind::Setting => setting_payload(store.conn(), entity_id),
        EntityKind::Link => link_payload(store.conn(), entity_id),
        EntityKind::Upload => upload_payload(store.conn(), entity_id),
        EntityKind::Template => {
            let Some(path) = template_path(store, entity_id) else {
                return Ok(None);
            };
            match fs::read(&path) {
                Ok(bytes) => Ok(Some(bytes)),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(error) => Err(PortError::Store(format!(
                    "cluster replication: template {entity_id}: {error}"
                ))),
            }
        }
        EntityKind::Planned => {
            let Some((workout_id, planned_on)) = planned_parts(entity_id) else {
                return Ok(None);
            };
            let exists: Option<i64> = store
                .conn()
                .query_row(
                    "SELECT 1 FROM planned_entries WHERE workout_id = ?1 AND planned_on = ?2 LIMIT 1",
                    params![workout_id, planned_on],
                    |row| row.get(0),
                )
                .optional()
                .map_err(db_error)?;
            if exists.is_none() {
                return Ok(None);
            }
            let payload = serde_json::json!({
                "workoutId": workout_id,
                "plannedOn": planned_on,
            });
            Ok(Some(
                serde_json::to_vec(&payload).map_err(|error| corrupt("planned payload", error))?,
            ))
        }
    }
}

/// The local value of one entity as text — the old value of a replaced row.
fn local_text(
    store: &SqliteStore,
    kind: EntityKind,
    entity_id: &str,
) -> Result<Option<String>, PortError> {
    match kind {
        EntityKind::Ride => Ok(None),
        EntityKind::Setting => setting_text(store.conn(), entity_id),
        EntityKind::Link => link_text(store.conn(), entity_id),
        EntityKind::Upload => upload_text(store.conn(), entity_id),
        EntityKind::Template => match template_path(store, entity_id) {
            Some(path) => match fs::read_to_string(&path) {
                Ok(text) => Ok(Some(text)),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(error) => Err(PortError::Store(format!(
                    "cluster replication: template {entity_id}: {error}"
                ))),
            },
            None => Ok(None),
        },
        EntityKind::Planned => Ok(payload_of(store, kind, entity_id)?
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())),
    }
}

/// The meta HLC of one entity inside `conn`.
fn meta_hlc_in(
    conn: &Connection,
    kind: EntityKind,
    entity_id: &str,
) -> Result<Option<Hlc>, PortError> {
    let raw: Option<(i64, i64, String)> = conn
        .query_row(
            "SELECT hlc_phys_ms, hlc_logical, origin_device_id FROM cluster_replication_meta \
             WHERE entity_kind = ?1 AND entity_id = ?2",
            params![kind.word(), entity_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(db_error)?;
    raw.map(|(phys, logical, device)| {
        Ok(Hlc {
            phys_ms: u64::try_from(phys).map_err(|_| corrupt("hlc_phys_ms", phys))?,
            logical: u32::try_from(logical).map_err(|_| corrupt("hlc_logical", logical))?,
            device_id: device,
        })
    })
    .transpose()
}

fn tombstone_hlc_in(
    conn: &Connection,
    kind: EntityKind,
    entity_id: &str,
) -> Result<Option<Hlc>, PortError> {
    let raw: Option<(i64, i64, String)> = conn
        .query_row(
            "SELECT hlc_phys_ms, hlc_logical, origin_device_id FROM cluster_replication_tombstones \
             WHERE entity_kind = ?1 AND entity_id = ?2",
            params![kind.word(), entity_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(db_error)?;
    raw.map(|(phys, logical, device)| {
        Ok(Hlc {
            phys_ms: u64::try_from(phys).map_err(|_| corrupt("hlc_phys_ms", phys))?,
            logical: u32::try_from(logical).map_err(|_| corrupt("hlc_logical", logical))?,
            device_id: device,
        })
    })
    .transpose()
}

fn write_meta_in(
    conn: &Connection,
    kind: EntityKind,
    entity_id: &str,
    hlc: &Hlc,
    seq: u64,
) -> Result<(), PortError> {
    conn.execute(
        "INSERT INTO cluster_replication_meta \
         (entity_kind, entity_id, hlc_phys_ms, hlc_logical, origin_device_id, local_seq) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
         ON CONFLICT(entity_kind, entity_id) DO UPDATE SET \
           hlc_phys_ms = excluded.hlc_phys_ms, \
           hlc_logical = excluded.hlc_logical, \
           origin_device_id = excluded.origin_device_id, \
           local_seq = excluded.local_seq",
        params![
            kind.word(),
            entity_id,
            hlc.phys_ms as i64,
            i64::from(hlc.logical),
            hlc.device_id,
            seq as i64
        ],
    )
    .map_err(db_error)?;
    Ok(())
}

fn write_tombstone_in(
    conn: &Connection,
    kind: EntityKind,
    entity_id: &str,
    hlc: &Hlc,
    seq: u64,
    deleted_at_ms: i64,
    reason: &str,
) -> Result<(), PortError> {
    conn.execute(
        "INSERT INTO cluster_replication_tombstones \
         (entity_kind, entity_id, hlc_phys_ms, hlc_logical, origin_device_id, local_seq, \
          deleted_at_ms, reason) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
         ON CONFLICT(entity_kind, entity_id) DO UPDATE SET \
           hlc_phys_ms = excluded.hlc_phys_ms, \
           hlc_logical = excluded.hlc_logical, \
           origin_device_id = excluded.origin_device_id, \
           local_seq = excluded.local_seq, \
           deleted_at_ms = excluded.deleted_at_ms, \
           reason = excluded.reason",
        params![
            kind.word(),
            entity_id,
            hlc.phys_ms as i64,
            i64::from(hlc.logical),
            hlc.device_id,
            seq as i64,
            deleted_at_ms,
            reason
        ],
    )
    .map_err(db_error)?;
    Ok(())
}

/// Append one local change to the chain inside an open transaction: the next
/// `local_seq` is `MAX(local_seq) + 1` over meta **and** tombstones. An
/// `upsert` writes the meta row (and clears a tombstone of the same key), a
/// `delete` removes the meta row and writes the tombstone.
pub(crate) fn record_local_change_in(
    conn: &Connection,
    kind: EntityKind,
    entity_id: &str,
    hlc: &Hlc,
    op: ChangeOp,
) -> Result<u64, PortError> {
    if entity_id.trim().is_empty() {
        return Err(PortError::Store(
            "cluster replication: entity id must not be empty".to_string(),
        ));
    }
    if op == ChangeOp::Delete && kind.upsert_only() {
        return Err(PortError::Store(format!(
            "cluster replication: the {} record has no delete (plan §10.3)",
            kind.word()
        )));
    }
    let seq = next_seq(conn)?;
    match op {
        ChangeOp::Upsert => {
            conn.execute(
                "DELETE FROM cluster_replication_tombstones WHERE entity_kind = ?1 AND entity_id = ?2",
                params![kind.word(), entity_id],
            )
            .map_err(db_error)?;
            write_meta_in(conn, kind, entity_id, hlc, seq)?;
        }
        ChangeOp::Delete => {
            conn.execute(
                "DELETE FROM cluster_replication_meta WHERE entity_kind = ?1 AND entity_id = ?2",
                params![kind.word(), entity_id],
            )
            .map_err(db_error)?;
            write_tombstone_in(
                conn,
                kind,
                entity_id,
                hlc,
                seq,
                i64::try_from(hlc.phys_ms).unwrap_or(i64::MAX),
                "athlete",
            )?;
        }
    }
    Ok(seq)
}

impl SqliteStore {
    /// Record a template change (`<data-dir>/workouts/<stem>.json` written,
    /// changed or removed) after the file operation.
    pub fn stamp_template_change(
        &mut self,
        entity_id: &str,
        op: ChangeOp,
    ) -> Result<(), PortError> {
        let Some(hlc) = self.next_local_hlc()? else {
            return Ok(());
        };
        let tx = self.write_tx().map_err(db_error)?;
        record_local_change_in(&tx, EntityKind::Template, entity_id, &hlc, op)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }
}

impl ClusterReplicationStorePort for SqliteStore {
    fn seed_missing_meta(&mut self, device_id: &str) -> Result<u32, PortError> {
        if device_id.trim().is_empty() {
            return Err(PortError::Store(
                "cluster replication: seed needs this device's id".to_string(),
            ));
        }
        let origin = Hlc {
            phys_ms: 0,
            logical: 0,
            device_id: device_id.to_string(),
        };
        // Templates first: a file without meta gets the origin stamp, a meta
        // row whose file vanished becomes a tombstone. The folder is read
        // before the transaction opens (the transaction borrows the store).
        let stems = template_stems(self);
        let tx = self.write_tx().map_err(db_error)?;
        let mut written = 0u32;
        let existing_templates: BTreeSet<String> = {
            let mut stmt = tx
                .prepare(
                    "SELECT entity_id FROM cluster_replication_meta WHERE entity_kind = 'template'",
                )
                .map_err(db_error)?;
            let rows = stmt
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(db_error)?;
            let mut set = BTreeSet::new();
            for row in rows {
                set.insert(row.map_err(db_error)?);
            }
            set
        };
        for stem in &stems {
            if existing_templates.contains(stem) {
                continue;
            }
            let tombstone_hlc: Option<(i64, i64)> = tx
                .query_row(
                    "SELECT hlc_phys_ms, hlc_logical FROM cluster_replication_tombstones \
                     WHERE entity_kind = 'template' AND entity_id = ?1",
                    params![stem],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(db_error)?;
            // A file that exists again under a tombstoned stem is a new local
            // record (delete-then-recreate is a real user action, plan §4.3):
            // its stamp sits one tick above the tombstone so the peer takes it
            // instead of rejecting it as tombstoned.
            let stamp = match tombstone_hlc {
                Some((phys, logical)) => Hlc {
                    phys_ms: u64::try_from(phys).unwrap_or(0),
                    logical: u32::try_from(logical).unwrap_or(0).saturating_add(1),
                    device_id: device_id.to_string(),
                },
                None => origin.clone(),
            };
            let seq = next_seq(&tx)?;
            write_meta_in(&tx, EntityKind::Template, stem, &stamp, seq)?;
            written += 1;
        }
        let mut vanished: Vec<(String, Hlc)> = Vec::new();
        {
            let mut stmt = tx
                .prepare(
                    "SELECT entity_id, hlc_phys_ms, hlc_logical FROM cluster_replication_meta \
                     WHERE entity_kind = 'template'",
                )
                .map_err(db_error)?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, i64>(2)?,
                    ))
                })
                .map_err(db_error)?;
            for row in rows {
                let (stem, phys, logical) = row.map_err(db_error)?;
                if !stems.contains(&stem) {
                    vanished.push((
                        stem,
                        Hlc {
                            phys_ms: u64::try_from(phys).unwrap_or(0),
                            logical: u32::try_from(logical).unwrap_or(0),
                            device_id: device_id.to_string(),
                        },
                    ));
                }
            }
        }
        for (stem, meta_hlc) in vanished {
            let tombstone = Hlc {
                phys_ms: meta_hlc.phys_ms,
                logical: meta_hlc.logical.saturating_add(1),
                device_id: device_id.to_string(),
            };
            let seq = next_seq(&tx)?;
            tx.execute(
                "DELETE FROM cluster_replication_meta WHERE entity_kind = 'template' AND entity_id = ?1",
                params![stem],
            )
            .map_err(db_error)?;
            write_tombstone_in(
                &tx,
                EntityKind::Template,
                &stem,
                &tombstone,
                seq,
                0,
                "athlete",
            )?;
        }

        // Rides that have no meta and no tombstone yet.
        let rides: Vec<String> = {
            let mut stmt = tx
                .prepare(
                    "SELECT ride_id FROM ride_headers \
                     WHERE ride_id NOT IN (SELECT entity_id FROM cluster_replication_meta \
                                           WHERE entity_kind = 'ride') \
                     AND ride_id NOT IN (SELECT entity_id FROM cluster_replication_tombstones \
                                         WHERE entity_kind = 'ride') \
                     ORDER BY started_at_ms ASC, ride_id ASC",
                )
                .map_err(db_error)?;
            let rows = stmt
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(db_error)?;
            let mut rides = Vec::new();
            for row in rows {
                rides.push(row.map_err(db_error)?);
            }
            rides
        };
        for ride_id in rides {
            let seq = next_seq(&tx)?;
            write_meta_in(&tx, EntityKind::Ride, &ride_id, &origin, seq)?;
            written += 1;
        }

        // The replicated setting keys (plan §10.3, §10.4): the eleven scalar
        // columns, the two whole-table keys and — per destination — the
        // switches, the athlete-value direction and proposal and the field
        // mapping columns that have a row right now. A key without a row
        // seeds nothing: the absence stays the default.
        for key in present_setting_keys(&tx)? {
            let existing: Option<i64> = tx
                .query_row(
                    "SELECT 1 FROM cluster_replication_meta \
                     WHERE entity_kind = 'setting' AND entity_id = ?1",
                    params![key],
                    |row| row.get(0),
                )
                .optional()
                .map_err(db_error)?;
            if existing.is_some() {
                continue;
            }
            let seq = next_seq(&tx)?;
            write_meta_in(&tx, EntityKind::Setting, &key, &origin, seq)?;
            written += 1;
        }

        // One `link` record per destination this device holds a `saved`
        // credential for (plan §10.4); `link` and `upload` records are never
        // stamped generically.
        written += seed_link_records_in(&tx, device_id)?;

        // Planned entries as the set `<workout_id>@<YYYY-MM-DD>`.
        let planned: Vec<(String, String)> = {
            let mut stmt = tx
                .prepare("SELECT workout_id, planned_on FROM planned_entries ORDER BY planned_on ASC, id ASC")
                .map_err(db_error)?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(db_error)?;
            let mut planned = Vec::new();
            for row in rows {
                planned.push(row.map_err(db_error)?);
            }
            planned
        };
        for (workout_id, planned_on) in planned {
            let entity_id = format!("{workout_id}@{planned_on}");
            let existing: Option<i64> = tx
                .query_row(
                    "SELECT 1 FROM cluster_replication_meta \
                     WHERE entity_kind = 'planned' AND entity_id = ?1",
                    params![entity_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(db_error)?;
            if existing.is_some() {
                continue;
            }
            let tombstone_hlc: Option<(i64, i64)> = tx
                .query_row(
                    "SELECT hlc_phys_ms, hlc_logical FROM cluster_replication_tombstones \
                     WHERE entity_kind = 'planned' AND entity_id = ?1",
                    params![entity_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(db_error)?;
            // Same rule as the templates: an entry that is back after its
            // tombstone is a new local record and beats the tombstone.
            let stamp = match tombstone_hlc {
                Some((phys, logical)) => Hlc {
                    phys_ms: u64::try_from(phys).unwrap_or(0),
                    logical: u32::try_from(logical).unwrap_or(0).saturating_add(1),
                    device_id: device_id.to_string(),
                },
                None => origin.clone(),
            };
            let seq = next_seq(&tx)?;
            write_meta_in(&tx, EntityKind::Planned, &entity_id, &stamp, seq)?;
            written += 1;
        }

        tx.commit().map_err(db_error)?;
        Ok(written)
    }

    fn changes_after(&self, seq: u64) -> Result<Vec<RepChange>, PortError> {
        let mut changes = Vec::new();
        {
            let mut stmt = self
                .conn()
                .prepare(
                    "SELECT local_seq, entity_kind, entity_id, hlc_phys_ms, hlc_logical, \
                            origin_device_id FROM cluster_replication_meta \
                     WHERE local_seq > ?1 ORDER BY local_seq ASC",
                )
                .map_err(db_error)?;
            let rows = stmt
                .query_map(params![seq as i64], |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, String>(5)?,
                    ))
                })
                .map_err(db_error)?;
            for row in rows {
                let (local_seq, kind, entity_id, phys, logical, device) = row.map_err(db_error)?;
                changes.push(RepChange {
                    local_seq: u64::try_from(local_seq)
                        .map_err(|_| corrupt("local_seq", local_seq))?,
                    kind: parse_kind(&kind)?,
                    entity_id,
                    hlc: Hlc {
                        phys_ms: u64::try_from(phys).map_err(|_| corrupt("hlc_phys_ms", phys))?,
                        logical: u32::try_from(logical)
                            .map_err(|_| corrupt("hlc_logical", logical))?,
                        device_id: device,
                    },
                    op: ChangeOp::Upsert,
                });
            }
        }
        {
            let mut stmt = self
                .conn()
                .prepare(
                    "SELECT local_seq, entity_kind, entity_id, hlc_phys_ms, hlc_logical, \
                            origin_device_id FROM cluster_replication_tombstones \
                     WHERE local_seq > ?1 ORDER BY local_seq ASC",
                )
                .map_err(db_error)?;
            let rows = stmt
                .query_map(params![seq as i64], |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, String>(5)?,
                    ))
                })
                .map_err(db_error)?;
            for row in rows {
                let (local_seq, kind, entity_id, phys, logical, device) = row.map_err(db_error)?;
                changes.push(RepChange {
                    local_seq: u64::try_from(local_seq)
                        .map_err(|_| corrupt("local_seq", local_seq))?,
                    kind: parse_kind(&kind)?,
                    entity_id,
                    hlc: Hlc {
                        phys_ms: u64::try_from(phys).map_err(|_| corrupt("hlc_phys_ms", phys))?,
                        logical: u32::try_from(logical)
                            .map_err(|_| corrupt("hlc_logical", logical))?,
                        device_id: device,
                    },
                    op: ChangeOp::Delete,
                });
            }
        }
        changes.sort_by_key(|change| change.local_seq);
        Ok(changes)
    }

    fn record_for(
        &self,
        kind: EntityKind,
        entity_id: &str,
    ) -> Result<Option<ReplicatedRecord>, PortError> {
        let Some(hlc) = meta_hlc_in(self.conn(), kind, entity_id)? else {
            return Ok(None);
        };
        let Some(payload) = payload_of(self, kind, entity_id)? else {
            return Ok(None);
        };
        Ok(Some(ReplicatedRecord {
            kind,
            entity_id: entity_id.to_string(),
            hlc,
            payload,
        }))
    }

    fn local_value_of(
        &self,
        kind: EntityKind,
        entity_id: &str,
    ) -> Result<Option<String>, PortError> {
        local_text(self, kind, entity_id)
    }

    fn apply_remote(
        &mut self,
        record: &ReplicatedRecord,
        own_device_id: &str,
        now_ms: i64,
    ) -> Result<ApplyOutcome, PortError> {
        let payload = record.payload.clone();
        let existing_meta = meta_hlc_in(self.conn(), record.kind, &record.entity_id)?;
        // An `upload` record carries a ride's converged state: the tombstone
        // that forbids it is the **ride's** (plan §10.3, §10.5).
        let existing_tombstone = if record.kind == EntityKind::Upload {
            match upload_parts(&record.entity_id) {
                Some((ride_id, _destination)) => {
                    tombstone_hlc_in(self.conn(), EntityKind::Ride, &ride_id)?
                }
                None => {
                    return Err(corrupt("upload entity id", &record.entity_id));
                }
            }
        } else {
            tombstone_hlc_in(self.conn(), record.kind, &record.entity_id)?
        };
        let outcome = decide_apply(
            record.kind,
            &record.hlc,
            existing_meta.as_ref(),
            existing_tombstone.as_ref(),
        );
        if outcome != ApplyOutcome::Applied {
            return Ok(outcome);
        }
        let old_value = local_text(self, record.kind, &record.entity_id)?;
        let new_value = String::from_utf8_lossy(&payload).into_owned();

        if record.kind == EntityKind::Ride {
            if let Some(local) = payload_of(self, EntityKind::Ride, &record.entity_id)? {
                if local == payload {
                    // The same ride bytes: nothing to write, the meta HLC
                    // still advances under the convergence rule.
                    let tx = self.write_tx().map_err(db_error)?;
                    let seq = next_seq(&tx)?;
                    write_meta_in(&tx, record.kind, &record.entity_id, &record.hlc, seq)?;
                    tx.commit().map_err(db_error)?;
                    return Ok(ApplyOutcome::Applied);
                }
                // Rides are append-only: the same ride id is the same ride;
                // another content keeps the local copy (plan §6 point 2).
                return Ok(ApplyOutcome::KeptLocalConflict);
            }
            let tx = self.write_tx().map_err(db_error)?;
            write_ride_payload(&tx, &payload, &record.entity_id)?;
            let seq = next_seq(&tx)?;
            write_meta_in(&tx, record.kind, &record.entity_id, &record.hlc, seq)?;
            tx.commit().map_err(db_error)?;
            // A ride replicated from a peer enters the owner's queue (plan
            // §10.7): the owner uploads it once, and the converged state
            // travels back to the peer.
            self.enqueue_owned_rides(Some(vec![record.entity_id.clone()]), now_ms.max(0))?;
            return Ok(ApplyOutcome::Applied);
        }

        // The replaced own value is only named when the replaced value was
        // this device's own (plan §3 CLU-21): a value the peer itself wrote
        // earlier is simply taken over.
        let replace_own = existing_meta
            .as_ref()
            .map(|meta| meta.device_id == own_device_id)
            .unwrap_or(false);

        match record.kind {
            EntityKind::Setting => {
                let tx = self.write_tx().map_err(db_error)?;
                write_setting_payload(&tx, &record.entity_id, &payload)?;
                if replace_own && old_value.as_deref() != Some(new_value.as_str()) {
                    insert_replaced(
                        &tx,
                        record,
                        old_value.as_deref().unwrap_or(""),
                        &new_value,
                        now_ms,
                    )?;
                }
                let seq = next_seq(&tx)?;
                write_meta_in(&tx, record.kind, &record.entity_id, &record.hlc, seq)?;
                tx.execute(
                    "DELETE FROM cluster_replication_tombstones WHERE entity_kind = ?1 AND entity_id = ?2",
                    params![record.kind.word(), record.entity_id],
                )
                .map_err(db_error)?;
                tx.commit().map_err(db_error)?;
            }
            EntityKind::Link => {
                // The link record replaces `cluster_link_state` raw; a record
                // naming another device releases the credential and queue rows
                // in the same transaction (plan §10.6 point 1). No replaced
                // row: the link is a state, not an athlete input.
                let tx = self.write_tx().map_err(db_error)?;
                apply_link_record_in(&tx, &record.entity_id, &payload, own_device_id)?;
                let seq = next_seq(&tx)?;
                write_meta_in(&tx, record.kind, &record.entity_id, &record.hlc, seq)?;
                tx.commit().map_err(db_error)?;
                // A takeover that names **this** device runs the owner's
                // queue loop over the rides already stored here (plan §10.7).
                let owned_here = link_record_in(self.conn(), &record.entity_id)?
                    .map(|link| link.owned_by(own_device_id))
                    .unwrap_or(false);
                if owned_here {
                    self.enqueue_owned_rides(None, now_ms.max(0))?;
                }
            }
            EntityKind::Upload => {
                // The converged upload state writes the four converging
                // columns of `ride_sync_state`; the local attempt columns
                // stay (plan §10.5). No replaced row.
                let tx = self.write_tx().map_err(db_error)?;
                apply_upload_record_in(&tx, &record.entity_id, &payload, now_ms)?;
                let seq = next_seq(&tx)?;
                write_meta_in(&tx, record.kind, &record.entity_id, &record.hlc, seq)?;
                tx.commit().map_err(db_error)?;
            }
            EntityKind::Template => {
                let Some(path) = template_path(self, &record.entity_id) else {
                    return Err(PortError::Store(
                        "cluster replication: the store has no data dir for templates".to_string(),
                    ));
                };
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent).map_err(|error| {
                        PortError::Store(format!("cluster replication: template folder: {error}"))
                    })?;
                }
                fs::write(&path, &payload).map_err(|error| {
                    PortError::Store(format!(
                        "cluster replication: write template {}: {error}",
                        record.entity_id
                    ))
                })?;
                let tx = self.write_tx().map_err(db_error)?;
                if replace_own && old_value.as_deref() != Some(new_value.as_str()) {
                    insert_replaced(
                        &tx,
                        record,
                        old_value.as_deref().unwrap_or(""),
                        &new_value,
                        now_ms,
                    )?;
                }
                let seq = next_seq(&tx)?;
                write_meta_in(&tx, record.kind, &record.entity_id, &record.hlc, seq)?;
                tx.execute(
                    "DELETE FROM cluster_replication_tombstones WHERE entity_kind = ?1 AND entity_id = ?2",
                    params![record.kind.word(), record.entity_id],
                )
                .map_err(db_error)?;
                tx.commit().map_err(db_error)?;
            }
            EntityKind::Planned => {
                let value: Value = serde_json::from_slice(&payload)
                    .map_err(|error| corrupt("planned payload", error))?;
                let workout_id = value
                    .get("workoutId")
                    .and_then(Value::as_str)
                    .ok_or_else(|| corrupt("planned payload", "workoutId missing"))?
                    .to_string();
                let planned_on = value
                    .get("plannedOn")
                    .and_then(Value::as_str)
                    .ok_or_else(|| corrupt("planned payload", "plannedOn missing"))?
                    .to_string();
                let tx = self.write_tx().map_err(db_error)?;
                let present: Option<i64> = tx
                    .query_row(
                        "SELECT 1 FROM planned_entries WHERE workout_id = ?1 AND planned_on = ?2 LIMIT 1",
                        params![workout_id, planned_on],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(db_error)?;
                if present.is_none() {
                    tx.execute(
                        "INSERT INTO planned_entries (workout_id, planned_on) VALUES (?1, ?2)",
                        params![workout_id, planned_on],
                    )
                    .map_err(db_error)?;
                }
                // A planned entry is a set member: its own value text is the
                // same JSON the record carries, so there is nothing replaced
                // to name for the plan (the settings and templates carry it).
                let seq = next_seq(&tx)?;
                write_meta_in(&tx, record.kind, &record.entity_id, &record.hlc, seq)?;
                tx.execute(
                    "DELETE FROM cluster_replication_tombstones WHERE entity_kind = ?1 AND entity_id = ?2",
                    params![record.kind.word(), record.entity_id],
                )
                .map_err(db_error)?;
                tx.commit().map_err(db_error)?;
            }
            EntityKind::Ride => unreachable!("handled above"),
        }
        Ok(ApplyOutcome::Applied)
    }

    fn apply_remote_delete(
        &mut self,
        change: &RepChange,
        _own_device_id: &str,
        now_ms: i64,
    ) -> Result<ApplyOutcome, PortError> {
        // Settings are never deleted (plan §4.3): only LWW overwrites them.
        // The link record and the upload state know no delete either
        // (plan §10.3): "unowned" is a payload and a deleted ride's tombstone
        // carries the rest.
        if change.kind == EntityKind::Setting || change.kind.upsert_only() {
            return Ok(ApplyOutcome::RejectedStale);
        }
        let existing_meta = meta_hlc_in(self.conn(), change.kind, &change.entity_id)?;
        let existing_tombstone = tombstone_hlc_in(self.conn(), change.kind, &change.entity_id)?;
        let outcome = decide_delete(
            &change.hlc,
            existing_meta.as_ref(),
            existing_tombstone.as_ref(),
        );
        if outcome != ApplyOutcome::Applied {
            return Ok(outcome);
        }
        match change.kind {
            EntityKind::Ride => {
                // The same path a local delete takes: the `ride_deletions`
                // row plus every ride table in foreign-key order (plan §4.3).
                // The content hash of the record is read before the
                // transaction opens (it borrows the store for writing).
                let content_hash = self
                    .read_record_for_payload(&change.entity_id)?
                    .map(|record| sb_domain::content_hash(&record))
                    .unwrap_or_default();
                let tx = self.write_tx().map_err(db_error)?;
                let already: Option<i64> = tx
                    .query_row(
                        "SELECT 1 FROM ride_deletions WHERE ride_id = ?1",
                        params![change.entity_id],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(db_error)?;
                if already.is_none() {
                    tx.execute(
                        INSERT_DELETION,
                        params![change.entity_id, now_ms, "athlete", content_hash],
                    )
                    .map_err(db_error)?;
                    for statement in DELETE_RIDE_STATEMENTS {
                        tx.execute(statement, [change.entity_id.as_str()])
                            .map_err(db_error)?;
                    }
                }
                let seq = next_seq(&tx)?;
                tx.execute(
                    "DELETE FROM cluster_replication_meta WHERE entity_kind = ?1 AND entity_id = ?2",
                    params![change.kind.word(), change.entity_id],
                )
                .map_err(db_error)?;
                write_tombstone_in(
                    &tx,
                    change.kind,
                    &change.entity_id,
                    &change.hlc,
                    seq,
                    now_ms.max(0),
                    "athlete",
                )?;
                tx.commit().map_err(db_error)?;
            }
            EntityKind::Template => {
                if let Some(path) = template_path(self, &change.entity_id)
                    && let Err(error) = fs::remove_file(&path)
                    && error.kind() != std::io::ErrorKind::NotFound
                {
                    return Err(PortError::Store(format!(
                        "cluster replication: remove template {}: {error}",
                        change.entity_id
                    )));
                }
                let tx = self.write_tx().map_err(db_error)?;
                let seq = next_seq(&tx)?;
                tx.execute(
                    "DELETE FROM cluster_replication_meta WHERE entity_kind = ?1 AND entity_id = ?2",
                    params![change.kind.word(), change.entity_id],
                )
                .map_err(db_error)?;
                write_tombstone_in(
                    &tx,
                    change.kind,
                    &change.entity_id,
                    &change.hlc,
                    seq,
                    now_ms.max(0),
                    "athlete",
                )?;
                tx.commit().map_err(db_error)?;
            }
            EntityKind::Planned => {
                let Some((workout_id, planned_on)) = planned_parts(&change.entity_id) else {
                    return Err(corrupt("planned entity id", &change.entity_id));
                };
                let tx = self.write_tx().map_err(db_error)?;
                tx.execute(
                    "DELETE FROM planned_entries WHERE workout_id = ?1 AND planned_on = ?2",
                    params![workout_id, planned_on],
                )
                .map_err(db_error)?;
                let seq = next_seq(&tx)?;
                tx.execute(
                    "DELETE FROM cluster_replication_meta WHERE entity_kind = ?1 AND entity_id = ?2",
                    params![change.kind.word(), change.entity_id],
                )
                .map_err(db_error)?;
                write_tombstone_in(
                    &tx,
                    change.kind,
                    &change.entity_id,
                    &change.hlc,
                    seq,
                    now_ms.max(0),
                    "athlete",
                )?;
                tx.commit().map_err(db_error)?;
            }
            EntityKind::Setting | EntityKind::Link | EntityKind::Upload => {
                unreachable!("guarded above")
            }
        }
        Ok(ApplyOutcome::Applied)
    }

    fn record_local_change(
        &mut self,
        kind: EntityKind,
        entity_id: &str,
        hlc: &Hlc,
        op: ChangeOp,
    ) -> Result<u64, PortError> {
        let tx = self.write_tx().map_err(db_error)?;
        let seq = record_local_change_in(&tx, kind, entity_id, hlc, op)?;
        tx.commit().map_err(db_error)?;
        Ok(seq)
    }

    fn cursors(&self) -> Result<Vec<PeerCursor>, PortError> {
        let mut stmt = self
            .conn()
            .prepare(
                "SELECT device_id, peer_applied_seq, peer_acked_local_seq, \
                        last_converged_at_ms, state \
                 FROM cluster_replication_cursors ORDER BY device_id ASC",
            )
            .map_err(db_error)?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, Option<i64>>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })
            .map_err(db_error)?;
        let mut cursors = Vec::new();
        for row in rows {
            let (device_id, applied, acked, converged, state) = row.map_err(db_error)?;
            cursors.push(PeerCursor {
                device_id,
                peer_applied_seq: u64::try_from(applied)
                    .map_err(|_| corrupt("peer_applied_seq", applied))?,
                peer_acked_local_seq: u64::try_from(acked)
                    .map_err(|_| corrupt("peer_acked_local_seq", acked))?,
                last_converged_at_ms: converged,
                state: parse_state(&state)?,
            });
        }
        Ok(cursors)
    }

    fn save_cursor(&mut self, cursor: &PeerCursor) -> Result<(), PortError> {
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute(
            "INSERT INTO cluster_replication_cursors \
             (device_id, peer_applied_seq, peer_acked_local_seq, last_converged_at_ms, state) \
             VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT(device_id) DO UPDATE SET \
               peer_applied_seq = excluded.peer_applied_seq, \
               peer_acked_local_seq = excluded.peer_acked_local_seq, \
               last_converged_at_ms = excluded.last_converged_at_ms, \
               state = excluded.state",
            params![
                cursor.device_id,
                cursor.peer_applied_seq as i64,
                cursor.peer_acked_local_seq as i64,
                cursor.last_converged_at_ms,
                cursor.state.word()
            ],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn pending_count(&self, peer_acked_local_seq: u64) -> Result<u32, PortError> {
        let count: i64 = self
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM \
                 (SELECT local_seq FROM cluster_replication_meta WHERE local_seq > ?1 \
                  UNION ALL \
                  SELECT local_seq FROM cluster_replication_tombstones WHERE local_seq > ?1)",
                params![peer_acked_local_seq as i64],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        u32::try_from(count).map_err(|_| corrupt("pending count", count))
    }

    fn digest(&self, kind: EntityKind) -> Result<KindDigest, PortError> {
        let count: i64 = self
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM \
                 (SELECT 1 FROM cluster_replication_meta WHERE entity_kind = ?1 \
                  UNION ALL \
                  SELECT 1 FROM cluster_replication_tombstones WHERE entity_kind = ?1)",
                params![kind.word()],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        let newest: Option<(i64, i64, String)> = self
            .conn()
            .query_row(
                "SELECT hlc_phys_ms, hlc_logical, origin_device_id FROM \
                 (SELECT hlc_phys_ms, hlc_logical, origin_device_id FROM cluster_replication_meta \
                    WHERE entity_kind = ?1 \
                  UNION ALL \
                  SELECT hlc_phys_ms, hlc_logical, origin_device_id FROM cluster_replication_tombstones \
                    WHERE entity_kind = ?1) \
                 ORDER BY hlc_phys_ms DESC, hlc_logical DESC, origin_device_id ASC LIMIT 1",
                params![kind.word()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(db_error)?;
        let newest_hlc = newest
            .map(|(phys, logical, device)| -> Result<Hlc, PortError> {
                Ok(Hlc {
                    phys_ms: u64::try_from(phys).map_err(|_| corrupt("hlc_phys_ms", phys))?,
                    logical: u32::try_from(logical).map_err(|_| corrupt("hlc_logical", logical))?,
                    device_id: device,
                })
            })
            .transpose()?;
        Ok(KindDigest {
            kind,
            count: u64::try_from(count).map_err(|_| corrupt("digest count", count))?,
            newest_hlc,
        })
    }

    fn last_replaced(
        &self,
        kind: EntityKind,
        entity_id: &str,
    ) -> Result<Option<ReplacedValue>, PortError> {
        let mut stmt = self
            .conn()
            .prepare(
                "SELECT entity_kind, entity_id, value_key, old_value, new_value, from_device_id, at_ms \
                 FROM cluster_replication_replaced \
                 WHERE entity_kind = ?1 AND entity_id = ?2 ORDER BY id DESC LIMIT 1",
            )
            .map_err(db_error)?;
        let raw = stmt
            .query_row(params![kind.word(), entity_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, i64>(6)?,
                ))
            })
            .optional()
            .map_err(db_error)?;
        raw.map(
            |(kind, entity_id, key, old_value, new_value, from_device_id, at_ms)| {
                Ok(ReplacedValue {
                    kind: parse_kind(&kind)?,
                    entity_id,
                    key,
                    old_value,
                    new_value,
                    from_device_id,
                    at_ms,
                })
            },
        )
        .transpose()
    }

    fn latest_replaced(&self) -> Result<Option<ReplacedValue>, PortError> {
        let mut stmt = self
            .conn()
            .prepare(
                "SELECT entity_kind, entity_id, value_key, old_value, new_value, from_device_id, at_ms \
                 FROM cluster_replication_replaced ORDER BY id DESC LIMIT 1",
            )
            .map_err(db_error)?;
        let raw = stmt
            .query_row([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, i64>(6)?,
                ))
            })
            .optional()
            .map_err(db_error)?;
        raw.map(
            |(kind, entity_id, key, old_value, new_value, from_device_id, at_ms)| {
                Ok(ReplacedValue {
                    kind: parse_kind(&kind)?,
                    entity_id,
                    key,
                    old_value,
                    new_value,
                    from_device_id,
                    at_ms,
                })
            },
        )
        .transpose()
    }

    fn link_record(&self, destination: &str) -> Result<Option<LinkRecord>, PortError> {
        link_record_in(self.conn(), destination)
    }

    fn link_records(&self) -> Result<Vec<LinkRecord>, PortError> {
        link_records_in(self.conn())
    }

    fn links_to_release(&self, own_device_id: &str) -> Result<Vec<String>, PortError> {
        links_to_release_in(self.conn(), own_device_id)
    }

    fn release_link_destination(&mut self, destination: &str) -> Result<(), PortError> {
        let tx = self.write_tx().map_err(db_error)?;
        release_link_destination_in(&tx, destination)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }
}

fn insert_replaced(
    tx: &Transaction<'_>,
    record: &ReplicatedRecord,
    old_value: &str,
    new_value: &str,
    at_ms: i64,
) -> Result<(), PortError> {
    tx.execute(
        "INSERT INTO cluster_replication_replaced \
         (entity_kind, entity_id, value_key, old_value, new_value, from_device_id, at_ms) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            record.kind.word(),
            record.entity_id,
            record.entity_id,
            old_value,
            new_value,
            record.hlc.device_id,
            at_ms
        ],
    )
    .map_err(db_error)?;
    Ok(())
}

impl SqliteStore {
    /// The stored record of a ride at the moment it is deleted (its content
    /// hash goes into the ride tombstone of `ride_deletions`).
    fn read_record_for_payload(
        &self,
        ride_id: &str,
    ) -> Result<Option<sb_domain::RideRecord>, PortError> {
        let ride = sb_domain::RideId::new(ride_id.to_string())
            .map_err(|error| corrupt("ride_id", error))?;
        sb_ports::RideLogPort::read_record(self, &ride)
    }

    /// The owner's upload queue rule (plan §10.7): a ride in the owner's store
    /// enters that destination's queue once — while `ride_upload` is on and no
    /// converged `synced` record exists. `ride_ids` names the rides to look at,
    /// `None` is the whole store (the loop a takeover and a switched-on
    /// `ride_upload` run). A non-owner queues nothing.
    pub(crate) fn enqueue_owned_rides(
        &mut self,
        ride_ids: Option<Vec<String>>,
        queued_at_ms: i64,
    ) -> Result<(), PortError> {
        let destinations = crate::link_state::owned_upload_destinations(self.conn())?;
        if destinations.is_empty() {
            return Ok(());
        }
        let rides = match ride_ids {
            Some(rides) => rides,
            None => {
                let mut stmt = self
                    .conn()
                    .prepare(
                        "SELECT ride_id FROM ride_headers \
                         ORDER BY started_at_ms ASC, ride_id ASC",
                    )
                    .map_err(db_error)?;
                let rows = stmt
                    .query_map([], |row| row.get::<_, String>(0))
                    .map_err(db_error)?;
                let mut out = Vec::new();
                for row in rows {
                    out.push(row.map_err(db_error)?);
                }
                out
            }
        };
        for ride_id in rides {
            let Ok(ride) = sb_domain::RideId::new(ride_id.clone()) else {
                continue;
            };
            let Some(record) = self.read_record_for_payload(&ride_id)? else {
                continue;
            };
            let hash = sb_domain::content_hash(&record);
            for destination in &destinations {
                <SqliteStore as sb_ports::SyncQueuePort>::enqueue(
                    self,
                    &ride,
                    *destination,
                    queued_at_ms,
                    &hash,
                )?;
            }
        }
        Ok(())
    }
}
