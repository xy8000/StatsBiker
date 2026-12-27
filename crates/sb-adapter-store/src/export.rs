//! The full-store dump adapter (BE-43, DATA-12, Q34 = a).
//!
//! [`FullStoreExport`] implements [`StoreExportPort`] over the two halves of
//! the store this crate owns: the SQLite database ([`SqliteStore`]) and the
//! template folder `<data-dir>/workouts/` ([`TemplateFolder`]). One
//! `export_store` call renders the documented full-store JSON document
//! (`docs/architecture/full-store-export.md`): a `format_version` and a
//! section for every stored table plus the raw template files. Format 2
//! (BE-71, D-V4-13) keeps every format-1 section and adds the sync sections
//! (`sync_switches`, `sync_queue`, `ride_sync_state`, `ride_sync_conflicts`,
//! `ride_sync_conflict_fields`, `sync_audit_log`, `sync_credentials`,
//! `sync_remote_checks`). The credential section carries the keystore
//! reference and the last four characters only; no column of the store can
//! hold a key, and the dump never reads the OS keystore.
//!
//! **Read-only.** The dump runs inside one deferred read transaction (a
//! consistent snapshot of the database), executes `SELECT`s only, and never
//! touches a template file. No restore path, no delete, no network — v0.2 only
//! reads the store out (the restore half is DATA-10, v0.4).
//!
//! **Deterministic.** Every section has a fixed row order and every JSON
//! object carries its keys in the deterministic map order of the writer, so
//! two dumps of an unchanged store are byte-identical. The format — every
//! section, every field, the orders — is specified in
//! `docs/architecture/full-store-export.md`, which is the contract the v0.4
//! restore will read.

use std::fs;
use std::path::PathBuf;

use rusqlite::{Connection, ToSql, params};
use sb_ports::{FULL_STORE_FORMAT_VERSION, PortError, StoreExportPort};
use serde_json::{Map, Value, json};

use crate::db::{SqliteStore, db_error};
use crate::templates::{TemplateFolder, is_template_file};

/// The full-store dump over the database and the template folder (BE-43,
/// DATA-12, Q34 = a).
///
/// Holds the two store halves for the duration of the dump; nothing is copied
/// or cached, so a dump always reflects the store as it is at the call.
pub struct FullStoreExport<'a> {
    store: &'a SqliteStore,
    templates: &'a TemplateFolder,
}

impl<'a> FullStoreExport<'a> {
    /// Dump `store`'s database together with `templates`' folder.
    pub fn new(store: &'a SqliteStore, templates: &'a TemplateFolder) -> Self {
        Self { store, templates }
    }
}

impl StoreExportPort for FullStoreExport<'_> {
    fn export_store(&self) -> Result<String, PortError> {
        // One deferred read transaction: every SELECT below sees the same
        // snapshot, and the transaction is rolled back on drop — the dump
        // writes nothing.
        let tx = self
            .store
            .conn()
            .unchecked_transaction()
            .map_err(db_error)?;
        let mut doc = Map::new();
        doc.insert(
            "format_version".to_string(),
            json!(FULL_STORE_FORMAT_VERSION),
        );
        doc.insert("settings".to_string(), export_settings(&tx)?);
        doc.insert("source_priority".to_string(), export_source_priority(&tx)?);
        doc.insert(
            "remembered_devices".to_string(),
            export_remembered_devices(&tx)?,
        );
        doc.insert(
            "trainer_gear_watts".to_string(),
            export_trainer_gear_watts(&tx)?,
        );
        doc.insert("library_seed".to_string(), export_library_seed(&tx)?);
        doc.insert(
            "library_seed_starters".to_string(),
            export_library_seed_starters(&tx)?,
        );
        doc.insert("planned_entries".to_string(), export_planned_entries(&tx)?);
        doc.insert("last_ridden".to_string(), export_last_ridden(&tx)?);
        doc.insert("rides".to_string(), export_rides(&tx)?);
        doc.insert("ride_merges".to_string(), export_ride_merges(&tx)?);
        doc.insert("ride_deletions".to_string(), export_ride_deletions(&tx)?);
        // Format 3 (replication plan §4.7): the replication metadata and the
        // tombstones travel with the device copy — a device restored as a
        // copy would otherwise lose its HLC order and accept older values or
        // deleted rides again. Cursors and replaced values stay device-local
        // (§9.2).
        doc.insert(
            "cluster_replication".to_string(),
            export_cluster_replication(&tx)?,
        );
        // Format 2 (BE-71, D-V4-13): the sync tables. Every column is
        // emitted; no column of the store can hold a credential key — the
        // credential section carries the keystore reference, the last four
        // and the record's own fields only.
        doc.insert("sync_switches".to_string(), export_sync_switches(&tx)?);
        doc.insert(
            "sync_field_mapping".to_string(),
            export_sync_field_mapping(&tx)?,
        );
        doc.insert("sync_queue".to_string(), export_sync_queue(&tx)?);
        doc.insert("ride_sync_state".to_string(), export_ride_sync_state(&tx)?);
        doc.insert(
            "ride_sync_conflicts".to_string(),
            export_ride_sync_conflicts(&tx)?,
        );
        doc.insert(
            "ride_sync_conflict_fields".to_string(),
            export_ride_sync_conflict_fields(&tx)?,
        );
        doc.insert("sync_audit_log".to_string(), export_sync_audit_log(&tx)?);
        doc.insert(
            "sync_credentials".to_string(),
            export_sync_credentials(&tx)?,
        );
        doc.insert(
            "sync_remote_checks".to_string(),
            export_sync_remote_checks(&tx)?,
        );
        // BE-83 (SYNC-10): the import's append-only audit log and its
        // watermark. Like `sync_audit_log` and `sync_remote_checks` they are
        // the import's own records — no column can hold a credential.
        doc.insert("import_audit".to_string(), export_import_audit(&tx)?);
        doc.insert("import_state".to_string(), export_import_state(&tx)?);
        // BE-84 (SYNC-15, NFR-45): the athlete-value direction, the athlete
        // record and the proposal on the table. No column can hold a
        // credential — the direction and the values are settings-shaped rows.
        doc.insert(
            "sync_athlete_values".to_string(),
            export_sync_athlete_values(&tx)?,
        );
        doc.insert(
            "sync_athlete_value_proposals".to_string(),
            export_sync_athlete_value_proposals(&tx)?,
        );
        doc.insert("templates".to_string(), export_templates(self.templates)?);
        drop(tx);

        let mut text = serde_json::to_string_pretty(&Value::Object(doc))
            .map_err(|error| PortError::Store(format!("full-store dump: {error}")))?;
        text.push('\n');
        Ok(text)
    }
}

// --- the typed column reader ------------------------------------------------ #

/// One column of a `SELECT`: the JSON key and how the SQLite value is read.
struct Col {
    key: &'static str,
    kind: Kind,
}

/// The JSON type of one column. `Bool` reads the 0/1 INTEGER flags of the
/// schema as JSON booleans; `Opt*` reads a nullable column as `null`.
#[derive(Clone, Copy)]
enum Kind {
    Int,
    OptInt,
    Bool,
    Text,
    OptText,
}

fn col(key: &'static str, kind: Kind) -> Col {
    Col { key, kind }
}

/// Run `sql` with `params` and read every row as an object with the columns
/// of `cols`, in the order the query returns them.
fn rows(
    conn: &Connection,
    sql: &str,
    params: &[&dyn ToSql],
    cols: &[Col],
) -> Result<Vec<Value>, PortError> {
    let mut stmt = conn.prepare(sql).map_err(db_error)?;
    let mut cursor = stmt.query(params).map_err(db_error)?;
    let mut out = Vec::new();
    while let Some(row) = cursor.next().map_err(db_error)? {
        let mut map = Map::new();
        for (index, column) in cols.iter().enumerate() {
            let value = match column.kind {
                Kind::Int => json!(row.get::<_, i64>(index).map_err(db_error)?),
                Kind::OptInt => match row.get::<_, Option<i64>>(index).map_err(db_error)? {
                    Some(value) => json!(value),
                    None => Value::Null,
                },
                Kind::Bool => json!(row.get::<_, i64>(index).map_err(db_error)? != 0),
                Kind::Text => json!(row.get::<_, String>(index).map_err(db_error)?),
                Kind::OptText => match row.get::<_, Option<String>>(index).map_err(db_error)? {
                    Some(value) => json!(value),
                    None => Value::Null,
                },
            };
            map.insert(column.key.to_string(), value);
        }
        out.push(Value::Object(map));
    }
    Ok(out)
}

/// The first row of `sql`, or `None` when the query returns no row (the
/// one-row tables of the settings database).
fn opt_row(
    conn: &Connection,
    sql: &str,
    params: &[&dyn ToSql],
    cols: &[Col],
) -> Result<Option<Value>, PortError> {
    let mut found = rows(conn, sql, params, cols)?;
    Ok(found.drain(..).next())
}

// --- the sections ----------------------------------------------------------- #

fn export_settings(conn: &Connection) -> Result<Value, PortError> {
    let settings = opt_row(
        conn,
        "SELECT id, ftp_w, ftp_is_default, start_scale_n, control_mode, \
                audio_countdown, audio_workout_end, audio_notice, max_hr_bpm, \
                max_hr_source, retention_policy, athlete_name FROM settings WHERE id = 1",
        &[],
        &[
            col("id", Kind::Int),
            col("ftp_w", Kind::Int),
            col("ftp_is_default", Kind::Bool),
            col("start_scale_n", Kind::Int),
            col("control_mode", Kind::Text),
            col("audio_countdown", Kind::Bool),
            col("audio_workout_end", Kind::Bool),
            col("audio_notice", Kind::Bool),
            col("max_hr_bpm", Kind::OptInt),
            col("max_hr_source", Kind::OptText),
            col("retention_policy", Kind::Text),
            col("athlete_name", Kind::Text),
        ],
    )?;
    // The settings table always carries its one row (migration 1 inserts it
    // and nothing deletes it); a missing row is a corrupt store, never a
    // silently invented default (PLT-09).
    settings.ok_or_else(|| PortError::Store("full-store dump: the settings row is missing".into()))
}

fn export_source_priority(conn: &Connection) -> Result<Value, PortError> {
    Ok(Value::Array(rows(
        conn,
        "SELECT metric, device_id, rank FROM source_priority ORDER BY metric ASC, rank ASC",
        &[],
        &[
            col("metric", Kind::Text),
            col("device_id", Kind::Text),
            col("rank", Kind::Int),
        ],
    )?))
}

fn export_remembered_devices(conn: &Connection) -> Result<Value, PortError> {
    Ok(Value::Array(rows(
        conn,
        "SELECT position, device_id, name, role FROM remembered_devices ORDER BY position ASC",
        &[],
        &[
            col("position", Kind::Int),
            col("device_id", Kind::Text),
            col("name", Kind::Text),
            col("role", Kind::Text),
        ],
    )?))
}

fn export_trainer_gear_watts(conn: &Connection) -> Result<Value, PortError> {
    Ok(Value::Array(rows(
        conn,
        "SELECT device_id, gear, watts, updated_at_ms FROM trainer_gear_watts \
         ORDER BY device_id ASC, gear ASC",
        &[],
        &[
            col("device_id", Kind::Text),
            col("gear", Kind::Int),
            col("watts", Kind::Int),
            col("updated_at_ms", Kind::Int),
        ],
    )?))
}

fn export_library_seed(conn: &Connection) -> Result<Value, PortError> {
    Ok(opt_row(
        conn,
        "SELECT id FROM library_seed WHERE id = 1",
        &[],
        &[col("id", Kind::Int)],
    )?
    .unwrap_or(Value::Null))
}

/// The starter-seed identity ledger (migration 27, #335): one object per
/// starter identity already handed to the folder, ordered `starter_id ASC`.
fn export_library_seed_starters(conn: &Connection) -> Result<Value, PortError> {
    Ok(Value::Array(rows(
        conn,
        "SELECT starter_id FROM library_seed_starters ORDER BY starter_id ASC",
        &[],
        &[col("starter_id", Kind::Text)],
    )?))
}

fn export_planned_entries(conn: &Connection) -> Result<Value, PortError> {
    Ok(Value::Array(rows(
        conn,
        "SELECT id, workout_id, planned_on FROM planned_entries \
         ORDER BY planned_on ASC, id ASC",
        &[],
        &[
            col("id", Kind::Int),
            col("workout_id", Kind::Text),
            col("planned_on", Kind::Text),
        ],
    )?))
}

fn export_last_ridden(conn: &Connection) -> Result<Value, PortError> {
    Ok(opt_row(
        conn,
        "SELECT id, workout_id FROM last_ridden WHERE id = 1",
        &[],
        &[col("id", Kind::Int), col("workout_id", Kind::Text)],
    )?
    .unwrap_or(Value::Null))
}

fn export_rides(conn: &Connection) -> Result<Value, PortError> {
    let ids = rows(
        conn,
        "SELECT ride_id FROM ride_headers ORDER BY started_at_ms ASC, ride_id ASC",
        &[],
        &[col("ride_id", Kind::Text)],
    )?;
    let mut rides = Vec::with_capacity(ids.len());
    for header in ids {
        let ride_id = header
            .get("ride_id")
            .and_then(Value::as_str)
            .expect("the id row carries its ride_id")
            .to_string();
        if let Some(ride) = export_one_ride(conn, &ride_id)? {
            rides.push(ride);
        }
    }
    Ok(Value::Array(rides))
}

/// One ride in the form of the full-store document §5: the header and every
/// ride set (devices, device roles, interventions, samples, gaps, connection
/// log, plan, finalisation, HR-zone times). `None` when the ride is not in
/// the store. The cluster replication sends this document as a ride's
/// payload (replication plan §4.3).
pub(crate) fn export_one_ride(
    conn: &Connection,
    ride_id: &str,
) -> Result<Option<Value>, PortError> {
    let header = opt_row(
        conn,
        "SELECT ride_id, schema_version, started_at_ms, base_ftp_w, start_scale_n, \
                step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
                start_mode_source, max_hr_source, free_ride, plan_checksum, import_source, \
                import_activity_id, import_format \
         FROM ride_headers WHERE ride_id = ?1",
        params![ride_id],
        &[
            col("ride_id", Kind::Text),
            col("schema_version", Kind::Int),
            col("started_at_ms", Kind::Int),
            col("base_ftp_w", Kind::Int),
            col("start_scale_n", Kind::Int),
            col("step_count", Kind::Int),
            col("effective_ftp_w", Kind::Int),
            col("zone_model", Kind::Text),
            col("max_hr_bpm", Kind::OptInt),
            col("start_mode", Kind::Text),
            col("start_mode_source", Kind::Text),
            col("max_hr_source", Kind::OptText),
            col("free_ride", Kind::Bool),
            col("plan_checksum", Kind::OptText),
            col("import_source", Kind::OptText),
            col("import_activity_id", Kind::OptText),
            col("import_format", Kind::OptText),
        ],
    )?;
    let Some(header) = header else {
        return Ok(None);
    };
    let mut ride = Map::new();
    ride.insert("header".to_string(), header);
    ride.insert(
        "devices".to_string(),
        Value::Array(rows(
            conn,
            "SELECT ride_id, ordinal, device_id, device_name FROM ride_devices \
             WHERE ride_id = ?1 ORDER BY ordinal ASC",
            params![ride_id],
            &[
                col("ride_id", Kind::Text),
                col("ordinal", Kind::Int),
                col("device_id", Kind::Text),
                col("device_name", Kind::Text),
            ],
        )?),
    );
    ride.insert(
        "device_roles".to_string(),
        Value::Array(rows(
            conn,
            "SELECT ride_id, device_id, ordinal, role FROM ride_device_roles \
             WHERE ride_id = ?1 ORDER BY device_id ASC, ordinal ASC, role ASC",
            params![ride_id],
            &[
                col("ride_id", Kind::Text),
                col("device_id", Kind::Text),
                col("ordinal", Kind::Int),
                col("role", Kind::Text),
            ],
        )?),
    );
    ride.insert(
        "interventions".to_string(),
        Value::Array(rows(
            conn,
            "SELECT id, ride_id, at_ms, block_index, kind, lead_in_ms, to_mode, \
                    step_count, effective_ftp_w, ended_by, source_metric, \
                    from_device_id, to_device_id \
             FROM ride_interventions WHERE ride_id = ?1 ORDER BY id ASC",
            params![ride_id],
            &[
                col("id", Kind::Int),
                col("ride_id", Kind::Text),
                col("at_ms", Kind::Int),
                col("block_index", Kind::Int),
                col("kind", Kind::Text),
                col("lead_in_ms", Kind::OptInt),
                col("to_mode", Kind::OptText),
                col("step_count", Kind::OptInt),
                col("effective_ftp_w", Kind::OptInt),
                col("ended_by", Kind::OptText),
                col("source_metric", Kind::OptText),
                col("from_device_id", Kind::OptText),
                col("to_device_id", Kind::OptText),
            ],
        )?),
    );
    ride.insert(
        "samples".to_string(),
        Value::Array(rows(
            conn,
            "SELECT ride_id, seq, at_ms, device_id, metric, power_w, cadence_rpm, \
                    heart_rate_bpm, speed_kmh \
             FROM ride_samples WHERE ride_id = ?1 ORDER BY seq ASC",
            params![ride_id],
            &[
                col("ride_id", Kind::Text),
                col("seq", Kind::Int),
                col("at_ms", Kind::Int),
                col("device_id", Kind::Text),
                col("metric", Kind::Text),
                col("power_w", Kind::OptInt),
                col("cadence_rpm", Kind::OptInt),
                col("heart_rate_bpm", Kind::OptInt),
                col("speed_kmh", Kind::OptInt),
            ],
        )?),
    );
    ride.insert(
        "gaps".to_string(),
        Value::Array(rows(
            conn,
            "SELECT id, ride_id, source_device_id, source_metric, start_ms, end_ms, \
                    cause, expected_period_ms \
             FROM ride_gaps WHERE ride_id = ?1 ORDER BY id ASC",
            params![ride_id],
            &[
                col("id", Kind::Int),
                col("ride_id", Kind::Text),
                col("source_device_id", Kind::Text),
                col("source_metric", Kind::Text),
                col("start_ms", Kind::Int),
                col("end_ms", Kind::Int),
                col("cause", Kind::Text),
                col("expected_period_ms", Kind::Int),
            ],
        )?),
    );
    ride.insert(
        "connection_log".to_string(),
        Value::Array(rows(
            conn,
            "SELECT id, ride_id, at_ms, kind, fields FROM ride_connection_log \
             WHERE ride_id = ?1 ORDER BY id ASC",
            params![ride_id],
            &[
                col("id", Kind::Int),
                col("ride_id", Kind::Text),
                col("at_ms", Kind::Int),
                col("kind", Kind::Text),
                col("fields", Kind::Text),
            ],
        )?),
    );
    ride.insert("plan".to_string(), export_ride_plan(conn, ride_id)?);
    ride.insert(
        "finalisation".to_string(),
        export_finalisation(conn, ride_id)?,
    );
    ride.insert(
        "hr_zone_times".to_string(),
        Value::Array(rows(
            conn,
            "SELECT ride_id, zone_index, duration_ms FROM ride_hr_zone_times \
             WHERE ride_id = ?1 ORDER BY zone_index ASC",
            params![ride_id],
            &[
                col("ride_id", Kind::Text),
                col("zone_index", Kind::Int),
                col("duration_ms", Kind::Int),
            ],
        )?),
    );
    Ok(Some(Value::Object(ride)))
}

/// Format 3 (replication plan §4.7): the replication metadata and the
/// tombstones — one object per table, ordered by `local_seq` so the dump is
/// byte-identical between two dumps of the same store. The cursor and the
/// replaced-value rows stay device-local (§9.2).
fn export_cluster_replication(conn: &Connection) -> Result<Value, PortError> {
    Ok(json!({
        "meta": rows(
            conn,
            "SELECT entity_kind, entity_id, hlc_phys_ms, hlc_logical, origin_device_id, \
                    local_seq FROM cluster_replication_meta ORDER BY local_seq ASC",
            &[],
            &[
                col("entity_kind", Kind::Text),
                col("entity_id", Kind::Text),
                col("hlc_phys_ms", Kind::Int),
                col("hlc_logical", Kind::Int),
                col("origin_device_id", Kind::Text),
                col("local_seq", Kind::Int),
            ],
        )?,
        "tombstones": rows(
            conn,
            "SELECT entity_kind, entity_id, hlc_phys_ms, hlc_logical, origin_device_id, \
                    local_seq, deleted_at_ms, reason \
             FROM cluster_replication_tombstones ORDER BY local_seq ASC",
            &[],
            &[
                col("entity_kind", Kind::Text),
                col("entity_id", Kind::Text),
                col("hlc_phys_ms", Kind::Int),
                col("hlc_logical", Kind::Int),
                col("origin_device_id", Kind::Text),
                col("local_seq", Kind::Int),
                col("deleted_at_ms", Kind::Int),
                col("reason", Kind::Text),
            ],
        )?,
    }))
}

fn export_ride_plan(conn: &Connection, ride_id: &str) -> Result<Value, PortError> {
    let plan = opt_row(
        conn,
        "SELECT ride_id, workout_id, workout_name, repeat_count, total_duration_s, \
                plan_checksum FROM ride_plans WHERE ride_id = ?1",
        params![ride_id],
        &[
            col("ride_id", Kind::Text),
            col("workout_id", Kind::Text),
            col("workout_name", Kind::Text),
            col("repeat_count", Kind::OptInt),
            col("total_duration_s", Kind::Int),
            col("plan_checksum", Kind::Text),
        ],
    )?;
    match plan {
        None => Ok(Value::Null),
        Some(Value::Object(mut plan)) => {
            let blocks = rows(
                conn,
                "SELECT ride_id, ordinal, label, kind, duration_s, target_kind, \
                        from_kind, from_value, to_kind, to_value, cadence_rpm \
                 FROM ride_plan_blocks WHERE ride_id = ?1 ORDER BY ordinal ASC",
                params![ride_id],
                &[
                    col("ride_id", Kind::Text),
                    col("ordinal", Kind::Int),
                    col("label", Kind::Text),
                    col("kind", Kind::Text),
                    col("duration_s", Kind::Int),
                    col("target_kind", Kind::Text),
                    col("from_kind", Kind::Text),
                    col("from_value", Kind::Int),
                    col("to_kind", Kind::OptText),
                    col("to_value", Kind::OptInt),
                    col("cadence_rpm", Kind::OptInt),
                ],
            )?;
            plan.insert("blocks".to_string(), Value::Array(blocks));
            Ok(Value::Object(plan))
        }
        Some(_) => unreachable!("a plan row is an object"),
    }
}

fn export_finalisation(conn: &Connection, ride_id: &str) -> Result<Value, PortError> {
    Ok(opt_row(
        conn,
        "SELECT ride_id, ended_at_ms, duration_ms, work_kj, avg_power_w, finalised_seq, \
                content_hash, finalised_at_ms FROM ride_finalisations WHERE ride_id = ?1",
        params![ride_id],
        &[
            col("ride_id", Kind::Text),
            col("ended_at_ms", Kind::Int),
            col("duration_ms", Kind::Int),
            col("work_kj", Kind::OptInt),
            col("avg_power_w", Kind::OptInt),
            col("finalised_seq", Kind::Int),
            col("content_hash", Kind::Text),
            col("finalised_at_ms", Kind::Int),
        ],
    )?
    .unwrap_or(Value::Null))
}

fn export_ride_merges(conn: &Connection) -> Result<Value, PortError> {
    Ok(Value::Array(rows(
        conn,
        "SELECT ride_id, merged_into, merged_at_ms FROM ride_merges ORDER BY ride_id ASC",
        &[],
        &[
            col("ride_id", Kind::Text),
            col("merged_into", Kind::Text),
            col("merged_at_ms", Kind::Int),
        ],
    )?))
}

fn export_ride_deletions(conn: &Connection) -> Result<Value, PortError> {
    Ok(Value::Array(rows(
        conn,
        "SELECT ride_id, deleted_at_ms, reason, content_hash FROM ride_deletions \
         ORDER BY deleted_at_ms ASC, ride_id ASC",
        &[],
        &[
            col("ride_id", Kind::Text),
            col("deleted_at_ms", Kind::Int),
            col("reason", Kind::Text),
            col("content_hash", Kind::Text),
        ],
    )?))
}

// --- the sync sections (format 2, BE-71, D-V4-13) -------------------------- #

/// The four sync switches per destination (`sync_switches`, migration 20,
/// BE-53): 0/1 flags read as JSON booleans like every other flag of the
/// format; ordered `destination ASC`.
fn export_sync_switches(conn: &Connection) -> Result<Value, PortError> {
    Ok(Value::Array(rows(
        conn,
        "SELECT destination, metadata, planned_workouts, template_library, ride_upload \
         FROM sync_switches ORDER BY destination ASC",
        &[],
        &[
            col("destination", Kind::Text),
            col("metadata", Kind::Bool),
            col("planned_workouts", Kind::Bool),
            col("template_library", Kind::Bool),
            col("ride_upload", Kind::Bool),
        ],
    )?))
}

/// The per-destination field mapping (`sync_field_mapping`, migration 31,
/// BE-81, SYNC-12): the four fields' source values and opt-out flags per
/// outbound destination, ordered `destination ASC`. Empty when no mapping was
/// ever written (the drawn defaults are the port's read of a missing row).
fn export_sync_field_mapping(conn: &Connection) -> Result<Value, PortError> {
    Ok(Value::Array(rows(
        conn,
        "SELECT destination, name_source, name_enabled, description_source, \
                description_enabled, privacy_source, privacy_enabled, sport_type_source, \
                sport_type_enabled FROM sync_field_mapping ORDER BY destination ASC",
        &[],
        &[
            col("destination", Kind::Text),
            col("name_source", Kind::Text),
            col("name_enabled", Kind::Bool),
            col("description_source", Kind::Text),
            col("description_enabled", Kind::Bool),
            col("privacy_source", Kind::Text),
            col("privacy_enabled", Kind::Bool),
            col("sport_type_source", Kind::Text),
            col("sport_type_enabled", Kind::Bool),
        ],
    )?))
}

/// The sync queue (`sync_queue`, migration 21, BE-58): the work waiting for
/// one ride at one destination; ordered `destination ASC, queued_at_ms ASC,
/// ride_id ASC`.
fn export_sync_queue(conn: &Connection) -> Result<Value, PortError> {
    Ok(Value::Array(rows(
        conn,
        "SELECT ride_id, destination, queued_at_ms, attempts, next_attempt_at_ms, \
                state, content_hash FROM sync_queue \
         ORDER BY destination ASC, queued_at_ms ASC, ride_id ASC",
        &[],
        &[
            col("ride_id", Kind::Text),
            col("destination", Kind::Text),
            col("queued_at_ms", Kind::Int),
            col("attempts", Kind::Int),
            col("next_attempt_at_ms", Kind::OptInt),
            col("state", Kind::Text),
            col("content_hash", Kind::Text),
        ],
    )?))
}

/// The per-ride, per-destination sync state (`ride_sync_state`, migration 21,
/// BE-58); ordered `destination ASC, ride_id ASC`.
fn export_ride_sync_state(conn: &Connection) -> Result<Value, PortError> {
    Ok(Value::Array(rows(
        conn,
        "SELECT ride_id, destination, state, remote_id, uploaded_at_epoch_ms, \
                content_hash, http_status, error_text, remote_missing, updated_at_ms \
         FROM ride_sync_state ORDER BY destination ASC, ride_id ASC",
        &[],
        &[
            col("ride_id", Kind::Text),
            col("destination", Kind::Text),
            col("state", Kind::Text),
            col("remote_id", Kind::OptText),
            col("uploaded_at_epoch_ms", Kind::OptInt),
            col("content_hash", Kind::OptText),
            col("http_status", Kind::OptInt),
            col("error_text", Kind::OptText),
            col("remote_missing", Kind::Bool),
            col("updated_at_ms", Kind::Int),
        ],
    )?))
}

/// The conflict rows (`ride_sync_conflicts`, migration 23, BE-65); ordered
/// `destination ASC, ride_id ASC`.
fn export_ride_sync_conflicts(conn: &Connection) -> Result<Value, PortError> {
    Ok(Value::Array(rows(
        conn,
        "SELECT ride_id, destination, reason, detected_at_ms, resolved_at_ms, resolution \
         FROM ride_sync_conflicts ORDER BY destination ASC, ride_id ASC",
        &[],
        &[
            col("ride_id", Kind::Text),
            col("destination", Kind::Text),
            col("reason", Kind::Text),
            col("detected_at_ms", Kind::Int),
            col("resolved_at_ms", Kind::OptInt),
            col("resolution", Kind::OptText),
        ],
    )?))
}

/// The insert-only conflict-field evidence (`ride_sync_conflict_fields`,
/// migration 23, BE-65); ordered `destination ASC, ride_id ASC, field ASC`.
fn export_ride_sync_conflict_fields(conn: &Connection) -> Result<Value, PortError> {
    Ok(Value::Array(rows(
        conn,
        "SELECT ride_id, destination, field, local_value, remote_value \
         FROM ride_sync_conflict_fields \
         ORDER BY destination ASC, ride_id ASC, field ASC",
        &[],
        &[
            col("ride_id", Kind::Text),
            col("destination", Kind::Text),
            col("field", Kind::Text),
            col("local_value", Kind::Text),
            col("remote_value", Kind::Text),
        ],
    )?))
}

/// The append-only sync audit log (`sync_audit_log`, migration 21, BE-58), in
/// append order (`id ASC`).
fn export_sync_audit_log(conn: &Connection) -> Result<Value, PortError> {
    Ok(Value::Array(rows(
        conn,
        "SELECT id, ride_id, at_ms, destination, category, event, outcome, \
                http_status, error_text, actor \
         FROM sync_audit_log ORDER BY id ASC",
        &[],
        &[
            col("id", Kind::Int),
            col("ride_id", Kind::OptText),
            col("at_ms", Kind::Int),
            col("destination", Kind::Text),
            col("category", Kind::Text),
            col("event", Kind::Text),
            col("outcome", Kind::Text),
            col("http_status", Kind::OptInt),
            col("error_text", Kind::OptText),
            col("actor", Kind::Text),
        ],
    )?))
}

/// The credential records (`sync_credentials`, migration 22, BE-61): the
/// keystore reference (`secret_ref`), the key's last four characters
/// (`last_four`), the saved instant and the state word. **No column can hold
/// the key** — the key lives only in the OS keystore, which the dump never
/// reads, so the document carries no key material. Ordered `destination ASC`.
fn export_sync_credentials(conn: &Connection) -> Result<Value, PortError> {
    Ok(Value::Array(rows(
        conn,
        "SELECT destination, secret_ref, last_four, saved_at_ms, state \
         FROM sync_credentials ORDER BY destination ASC",
        &[],
        &[
            col("destination", Kind::Text),
            col("secret_ref", Kind::Text),
            col("last_four", Kind::Text),
            col("saved_at_ms", Kind::Int),
            col("state", Kind::Text),
        ],
    )?))
}

/// The remote-check cadence stamps (`sync_remote_checks`, migration 25,
/// BE-65 follow-up); ordered `destination ASC`.
fn export_sync_remote_checks(conn: &Connection) -> Result<Value, PortError> {
    Ok(Value::Array(rows(
        conn,
        "SELECT destination, last_checked_at_ms FROM sync_remote_checks \
         ORDER BY destination ASC",
        &[],
        &[
            col("destination", Kind::Text),
            col("last_checked_at_ms", Kind::Int),
        ],
    )?))
}

/// The import audit log (`import_audit`, migration 33, BE-83): the append-only
/// rows of the pull-only Garmin import — one per activity the run pulled, with
/// its source activity id, its own start, the ride it became (or `null`), the
/// event word and the outcome word (the detail names the DATA-07 rule of a
/// duplicate). Ordered `id ASC` (append order). No column can hold a credential.
fn export_import_audit(conn: &Connection) -> Result<Value, PortError> {
    Ok(Value::Array(rows(
        conn,
        "SELECT id, at_ms, destination, activity_id, started_at_epoch_ms, ride_id, \
                event, outcome, detail, actor \
         FROM import_audit ORDER BY id ASC",
        &[],
        &[
            col("id", Kind::Int),
            col("at_ms", Kind::Int),
            col("destination", Kind::Text),
            col("activity_id", Kind::Text),
            col("started_at_epoch_ms", Kind::OptInt),
            col("ride_id", Kind::OptText),
            col("event", Kind::Text),
            col("outcome", Kind::Text),
            col("detail", Kind::OptText),
            col("actor", Kind::Text),
        ],
    )?))
}

/// The import watermark (`import_state`, migration 33, BE-83): the pull-only
/// destination's newest activity start a completed import listed and when the
/// run ran; ordered `destination ASC`.
fn export_import_state(conn: &Connection) -> Result<Value, PortError> {
    Ok(Value::Array(rows(
        conn,
        "SELECT destination, last_activity_started_at_ms, last_run_at_ms \
         FROM import_state ORDER BY destination ASC",
        &[],
        &[
            col("destination", Kind::Text),
            col("last_activity_started_at_ms", Kind::Int),
            col("last_run_at_ms", Kind::Int),
        ],
    )?))
}

/// The athlete-value rows (`sync_athlete_values`, migration 34, BE-84,
/// SYNC-15): one row per destination with a direction, a record or a push —
/// the direction word, the athlete record's value/source/instant and the
/// `pushed_*` pair of the last `twoWay` push; ordered `destination ASC`. The
/// nullable record columns are `null` for a destination whose direction was
/// written before any value was confirmed or accepted.
fn export_sync_athlete_values(conn: &Connection) -> Result<Value, PortError> {
    Ok(Value::Array(rows(
        conn,
        "SELECT destination, direction, ftp_w, source, at_ms, pushed_ftp_w, pushed_at_ms \
         FROM sync_athlete_values ORDER BY destination ASC",
        &[],
        &[
            col("destination", Kind::Text),
            col("direction", Kind::Text),
            col("ftp_w", Kind::OptInt),
            col("source", Kind::OptText),
            col("at_ms", Kind::OptInt),
            col("pushed_ftp_w", Kind::OptInt),
            col("pushed_at_ms", Kind::OptInt),
        ],
    )?))
}

/// The proposal on the table (`sync_athlete_value_proposals`, migration 34,
/// BE-84, SYNC-15): the remote value, its source, the fetch instant, the local
/// value it was compared against, the destination's own `updated` instant and
/// the declined flag; ordered `destination ASC`.
fn export_sync_athlete_value_proposals(conn: &Connection) -> Result<Value, PortError> {
    Ok(Value::Array(rows(
        conn,
        "SELECT destination, ftp_w, source, fetched_at_ms, current_local_w, \
                remote_updated_at_ms, declined \
         FROM sync_athlete_value_proposals ORDER BY destination ASC",
        &[],
        &[
            col("destination", Kind::Text),
            col("ftp_w", Kind::Int),
            col("source", Kind::Text),
            col("fetched_at_ms", Kind::Int),
            col("current_local_w", Kind::Int),
            col("remote_updated_at_ms", Kind::OptInt),
            col("declined", Kind::Bool),
        ],
    )?))
}

/// The raw template files of `<data-dir>/workouts/`, sorted by file name
/// (WKT-01: only `.json` files are template files; anything else is ignored).
/// A missing folder holds no template — like the library load, an empty list,
/// not an error. An unreadable file is a loud store error (PLT-09).
fn export_templates(folder: &TemplateFolder) -> Result<Value, PortError> {
    let entries = match fs::read_dir(folder.dir()) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Value::Array(Vec::new()));
        }
        Err(error) => return Err(PortError::Store(format!("template folder: {error}"))),
    };
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    for entry in entries {
        let path = entry
            .map_err(|error| PortError::Store(format!("template folder: {error}")))?
            .path();
        if path.is_file() && is_template_file(&path) {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(|| {
                    PortError::Store(format!(
                        "template folder: unreadable file name {}",
                        path.display()
                    ))
                })?
                .to_string();
            files.push((name, path));
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut templates = Vec::with_capacity(files.len());
    for (file_name, path) in files {
        let content = fs::read_to_string(&path)
            .map_err(|error| PortError::Store(format!("template folder: {file_name}: {error}")))?;
        templates.push(json!({ "file_name": file_name, "content": content }));
    }
    Ok(Value::Array(templates))
}
