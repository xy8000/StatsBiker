//! The cluster link state (CLU-20, CLU-21, SYNC-15, SYNC-16, PLT-05;
//! `docs/planning/cluster-sync-plan.md` §10.3–§10.7).
//!
//! Three things live here, all of them plain SQLite rows of the one store:
//!
//! * **the replicated setting keys** — the closed key set `setting_cell`
//!   resolves: the ten `settings` columns plus `retention_policy`,
//!   `source_priority` and `trainer_gear_watts`, the four `sync_switches`
//!   flags per destination, the `sync_athlete_values` direction and proposal
//!   and the eight `sync_field_mapping` columns per outbound destination. One
//!   key is one last-writer-wins record on the ordinary `setting` chain; the
//!   payload is the canonical JSON value of plan §10.3;
//! * **the link record** (`cluster_link_state`, `entity_kind = 'link'`) —
//!   which device holds a destination's credential. A newer record naming
//!   another device releases this device's credential row and queue rows in
//!   the same transaction as it is applied;
//! * **the converged upload state** (`ride_sync_state`, `entity_kind =
//!   'upload'`) — the four converging columns `state`, `remote_id`,
//!   `uploaded_at_epoch_ms` and `content_hash` travel on the chain; the local
//!   attempt columns (`http_status`, `error_text`, `remote_missing`) stay here.
//!
//! Nothing in this module touches the OS keystore: the key deletion that
//! follows a displacement is the engine's (`SecretPort::delete`, plan §10.6
//! point 2) and the start-up reconcile's (`reconcile_link_ownership`).

use rusqlite::{Connection, OptionalExtension, params};
use sb_ports::{EntityKind, FieldMapping, Hlc, LinkRecord, PortError, SyncDestination};
use serde_json::{Value, json};

use crate::cluster_replication::{
    SETTING_COLUMNS, read_setting_value, record_local_change_in, write_setting_value,
};
use crate::db::db_error;

/// The scalar `settings` columns of the replicated key set: the ten documented
/// columns plus `retention_policy`, which replicates so every device prunes
/// the tombstones on the same policy (Q60 answered 2026-12-29, plan §10.4).
pub const SCALAR_SETTING_COLUMNS: [&str; 11] = [
    SETTING_COLUMNS[0],
    SETTING_COLUMNS[1],
    SETTING_COLUMNS[2],
    SETTING_COLUMNS[3],
    SETTING_COLUMNS[4],
    SETTING_COLUMNS[5],
    SETTING_COLUMNS[6],
    SETTING_COLUMNS[7],
    SETTING_COLUMNS[8],
    SETTING_COLUMNS[9],
    "retention_policy",
];

/// The whole-table setting keys (plan §10.3): one record carries the table as
/// a canonical JSON array.
pub const TABLE_SETTING_KEYS: [&str; 2] = ["source_priority", "trainer_gear_watts"];

/// The destinations the `sync_switches` and `sync_athlete_values` tables
/// carry (migrations 30 and 34); `garmin` is pull-only.
pub const SYNC_DESTINATIONS: [&str; 3] = ["intervals", "strava", "garmin"];

/// The destinations the `sync_field_mapping` table carries (migration 31).
pub const FIELD_DESTINATIONS: [&str; 2] = ["intervals", "strava"];

/// The four SYNC-16 switch columns.
pub const SWITCH_COLUMNS: [&str; 4] = [
    "metadata",
    "planned_workouts",
    "template_library",
    "ride_upload",
];

/// The eight `sync_field_mapping` columns (four fields, each a source and an
/// opt-out flag).
pub const FIELD_MAPPING_COLUMNS: [&str; 8] = [
    "name_source",
    "name_enabled",
    "description_source",
    "description_enabled",
    "privacy_source",
    "privacy_enabled",
    "sport_type_source",
    "sport_type_enabled",
];

/// The scalar replicated setting keys: the eleven `settings` columns and the
/// two whole-table keys (plan §10.3).
pub const REPLICATED_SETTING_KEYS: [&str; 13] = [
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
    "retention_policy",
    "source_priority",
    "trainer_gear_watts",
];

/// The twelve `sync_switches.<destination>.<switch>` keys (plan §10.3).
pub const SYNC_SWITCH_KEYS: [&str; 12] = [
    "sync_switches.intervals.metadata",
    "sync_switches.intervals.planned_workouts",
    "sync_switches.intervals.template_library",
    "sync_switches.intervals.ride_upload",
    "sync_switches.strava.metadata",
    "sync_switches.strava.planned_workouts",
    "sync_switches.strava.template_library",
    "sync_switches.strava.ride_upload",
    "sync_switches.garmin.metadata",
    "sync_switches.garmin.planned_workouts",
    "sync_switches.garmin.template_library",
    "sync_switches.garmin.ride_upload",
];

/// The six `sync_athlete_values.<destination>.<part>` keys (plan §10.3): the
/// SYNC-15 direction and the proposal of a destination.
pub const SYNC_ATHLETE_VALUE_KEYS: [&str; 6] = [
    "sync_athlete_values.intervals.direction",
    "sync_athlete_values.intervals.proposal",
    "sync_athlete_values.strava.direction",
    "sync_athlete_values.strava.proposal",
    "sync_athlete_values.garmin.direction",
    "sync_athlete_values.garmin.proposal",
];

/// The sixteen `sync_field_mapping.<destination>.<field>` keys (plan §10.3).
pub const SYNC_FIELD_MAPPING_KEYS: [&str; 16] = [
    "sync_field_mapping.intervals.name_source",
    "sync_field_mapping.intervals.name_enabled",
    "sync_field_mapping.intervals.description_source",
    "sync_field_mapping.intervals.description_enabled",
    "sync_field_mapping.intervals.privacy_source",
    "sync_field_mapping.intervals.privacy_enabled",
    "sync_field_mapping.intervals.sport_type_source",
    "sync_field_mapping.intervals.sport_type_enabled",
    "sync_field_mapping.strava.name_source",
    "sync_field_mapping.strava.name_enabled",
    "sync_field_mapping.strava.description_source",
    "sync_field_mapping.strava.description_enabled",
    "sync_field_mapping.strava.privacy_source",
    "sync_field_mapping.strava.privacy_enabled",
    "sync_field_mapping.strava.sport_type_source",
    "sync_field_mapping.strava.sport_type_enabled",
];

/// One replicated setting cell: where a key's value lives in the store
/// (plan §10.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingCell {
    /// A scalar column of the one `settings` row.
    Column(&'static str),
    /// The whole `source_priority` table as one array.
    SourcePriority,
    /// The whole `trainer_gear_watts` table as one array.
    TrainerGearWatts,
    /// One of the four SYNC-16 switches of a destination row.
    SyncSwitch {
        destination: &'static str,
        switch: &'static str,
    },
    /// The SYNC-15 direction word of a destination row.
    AthleteDirection { destination: &'static str },
    /// The SYNC-15 proposal of a destination (`null` when none is on the
    /// table).
    AthleteProposal { destination: &'static str },
    /// One column of a destination's `sync_field_mapping` row.
    FieldMapping {
        destination: &'static str,
        field: &'static str,
    },
}

fn corrupt(what: &str, value: impl std::fmt::Display) -> PortError {
    PortError::Store(format!("cluster link state: invalid {what} {value}"))
}

/// The one whitelist of the replicated setting keys (plan §10.3): resolves
/// `entity_id` of a `setting` record onto its cell. An unknown key is `None`
/// — the caller answers the loud [`PortError::Store`].
pub fn setting_cell(key: &str) -> Option<SettingCell> {
    if let Some(column) = SCALAR_SETTING_COLUMNS.into_iter().find(|c| *c == key) {
        return Some(SettingCell::Column(column));
    }
    if TABLE_SETTING_KEYS.contains(&key) {
        return Some(match key {
            "source_priority" => SettingCell::SourcePriority,
            _ => SettingCell::TrainerGearWatts,
        });
    }
    for full in SYNC_SWITCH_KEYS {
        if full == key {
            let mut parts = key.split('.');
            parts.next();
            let destination = parts.next()?;
            let switch = parts.next()?;
            let destination = SYNC_DESTINATIONS.into_iter().find(|d| *d == destination)?;
            let switch = SWITCH_COLUMNS.into_iter().find(|c| *c == switch)?;
            return Some(SettingCell::SyncSwitch {
                destination,
                switch,
            });
        }
    }
    for full in SYNC_ATHLETE_VALUE_KEYS {
        if full == key {
            let mut parts = key.split('.');
            parts.next();
            let destination = parts.next()?;
            let part = parts.next()?;
            let destination = SYNC_DESTINATIONS.into_iter().find(|d| *d == destination)?;
            return match part {
                "direction" => Some(SettingCell::AthleteDirection { destination }),
                "proposal" => Some(SettingCell::AthleteProposal { destination }),
                _ => None,
            };
        }
    }
    for full in SYNC_FIELD_MAPPING_KEYS {
        if full == key {
            let mut parts = key.split('.');
            parts.next();
            let destination = parts.next()?;
            let field = parts.next()?;
            let destination = FIELD_DESTINATIONS.into_iter().find(|d| *d == destination)?;
            let field = FIELD_MAPPING_COLUMNS.into_iter().find(|c| *c == field)?;
            return Some(SettingCell::FieldMapping { destination, field });
        }
    }
    None
}

fn sql_value_to_json(value: rusqlite::types::Value) -> Value {
    use rusqlite::types::Value as SqlValue;
    match value {
        SqlValue::Null => Value::Null,
        SqlValue::Integer(number) => Value::from(number),
        SqlValue::Real(number) => Value::from(number),
        SqlValue::Text(text) => Value::from(text),
        SqlValue::Blob(bytes) => Value::from(String::from_utf8_lossy(&bytes).into_owned()),
    }
}

fn read_one(conn: &Connection, sql: &str, bind: &str) -> Result<Option<Value>, PortError> {
    let raw: Option<rusqlite::types::Value> = conn
        .query_row(sql, params![bind], |row| {
            row.get::<_, rusqlite::types::Value>(0)
        })
        .optional()
        .map_err(db_error)?;
    Ok(raw.map(sql_value_to_json))
}

/// The current value of a cell as its canonical JSON value; `None` when the
/// row behind it does not exist at all (the absence that stays "default" and
/// seeds no record).
pub(crate) fn read_cell(conn: &Connection, cell: SettingCell) -> Result<Option<Value>, PortError> {
    match cell {
        SettingCell::Column(column) => read_setting_value(conn, column),
        SettingCell::SourcePriority => {
            let mut stmt = conn
                .prepare(
                    "SELECT metric, device_id, rank FROM source_priority \
                     ORDER BY metric ASC, rank ASC, device_id ASC",
                )
                .map_err(db_error)?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                    ))
                })
                .map_err(db_error)?;
            let mut out = Vec::new();
            for row in rows {
                let (metric, device_id, rank) = row.map_err(db_error)?;
                out.push(json!({"metric": metric, "deviceId": device_id, "rank": rank}));
            }
            let has_rows = !out.is_empty();
            Ok(has_rows.then_some(Value::Array(out)))
        }
        SettingCell::TrainerGearWatts => {
            let mut stmt = conn
                .prepare(
                    "SELECT device_id, gear, watts, updated_at_ms FROM trainer_gear_watts \
                     ORDER BY device_id ASC, gear ASC",
                )
                .map_err(db_error)?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, i64>(3)?,
                    ))
                })
                .map_err(db_error)?;
            let mut out = Vec::new();
            for row in rows {
                let (device_id, gear, watts, updated_at_ms) = row.map_err(db_error)?;
                out.push(json!({
                    "deviceId": device_id,
                    "gear": gear,
                    "watts": watts,
                    "updatedAtMs": updated_at_ms,
                }));
            }
            let has_rows = !out.is_empty();
            Ok(has_rows.then_some(Value::Array(out)))
        }
        SettingCell::SyncSwitch {
            destination,
            switch,
        } => {
            let sql = format!("SELECT {switch} FROM sync_switches WHERE destination = ?1");
            read_one(conn, &sql, destination)
        }
        SettingCell::AthleteDirection { destination } => read_one(
            conn,
            "SELECT direction FROM sync_athlete_values WHERE destination = ?1",
            destination,
        ),
        SettingCell::AthleteProposal { destination } => {
            let raw = conn
                .query_row(
                    "SELECT ftp_w, source, fetched_at_ms, current_local_w, \
                            remote_updated_at_ms, declined FROM sync_athlete_value_proposals \
                     WHERE destination = ?1",
                    params![destination],
                    |row| {
                        Ok((
                            row.get::<_, i64>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, i64>(2)?,
                            row.get::<_, i64>(3)?,
                            row.get::<_, Option<i64>>(4)?,
                            row.get::<_, i64>(5)?,
                        ))
                    },
                )
                .optional()
                .map_err(db_error)?;
            Ok(
                raw.map(|(ftp_w, source, fetched, local, remote_ms, declined)| {
                    json!({
                        "ftpW": ftp_w,
                        "source": source,
                        "fetchedAtMs": fetched,
                        "currentLocalW": local,
                        "remoteUpdatedAtMs": remote_ms,
                        "declined": declined,
                    })
                }),
            )
        }
        SettingCell::FieldMapping { destination, field } => {
            let sql = format!("SELECT {field} FROM sync_field_mapping WHERE destination = ?1");
            read_one(conn, &sql, destination)
        }
    }
}

fn value_i64(value: &Value, what: &str) -> Result<i64, PortError> {
    match value {
        Value::Number(number) => number.as_i64().ok_or_else(|| corrupt(what, number)),
        Value::Bool(flag) => Ok(i64::from(*flag)),
        other => Err(corrupt(what, other)),
    }
}

fn value_str<'a>(value: &'a Value, what: &str) -> Result<&'a str, PortError> {
    value.as_str().ok_or_else(|| corrupt(what, value))
}

fn destination_of(word: &str) -> Result<SyncDestination, PortError> {
    SyncDestination::ALL
        .into_iter()
        .find(|destination| destination.word() == word)
        .ok_or_else(|| corrupt("destination", word))
}

/// Write one cell raw from its canonical JSON value (never re-stamped).
pub(crate) fn write_cell(
    conn: &Connection,
    cell: SettingCell,
    value: &Value,
) -> Result<(), PortError> {
    match cell {
        SettingCell::Column(column) => write_setting_value(conn, column, value),
        SettingCell::SourcePriority => {
            let rows = value
                .as_array()
                .ok_or_else(|| corrupt("source_priority payload", value))?;
            conn.execute("DELETE FROM source_priority", [])
                .map_err(db_error)?;
            for row in rows {
                let metric = row
                    .get("metric")
                    .and_then(Value::as_str)
                    .ok_or_else(|| corrupt("source_priority row", row))?;
                let device_id = row
                    .get("deviceId")
                    .and_then(Value::as_str)
                    .ok_or_else(|| corrupt("source_priority row", row))?;
                let rank = row
                    .get("rank")
                    .map(|rank| value_i64(rank, "source_priority rank"))
                    .transpose()?
                    .ok_or_else(|| corrupt("source_priority row", row))?;
                conn.execute(
                    "INSERT INTO source_priority (metric, device_id, rank) VALUES (?1, ?2, ?3)",
                    params![metric, device_id, rank],
                )
                .map_err(db_error)?;
            }
            Ok(())
        }
        SettingCell::TrainerGearWatts => {
            let rows = value
                .as_array()
                .ok_or_else(|| corrupt("trainer_gear_watts payload", value))?;
            conn.execute("DELETE FROM trainer_gear_watts", [])
                .map_err(db_error)?;
            for row in rows {
                let device_id = row
                    .get("deviceId")
                    .and_then(Value::as_str)
                    .ok_or_else(|| corrupt("trainer_gear_watts row", row))?;
                let gear = value_i64(
                    row.get("gear")
                        .ok_or_else(|| corrupt("trainer_gear_watts row", row))?,
                    "trainer_gear_watts gear",
                )?;
                let watts = value_i64(
                    row.get("watts")
                        .ok_or_else(|| corrupt("trainer_gear_watts row", row))?,
                    "trainer_gear_watts watts",
                )?;
                let updated_at_ms = value_i64(
                    row.get("updatedAtMs")
                        .ok_or_else(|| corrupt("trainer_gear_watts row", row))?,
                    "trainer_gear_watts updatedAtMs",
                )?;
                conn.execute(
                    "INSERT INTO trainer_gear_watts (device_id, gear, watts, updated_at_ms) \
                     VALUES (?1, ?2, ?3, ?4)",
                    params![device_id, gear, watts, updated_at_ms],
                )
                .map_err(db_error)?;
            }
            Ok(())
        }
        SettingCell::SyncSwitch {
            destination,
            switch,
        } => {
            let flag = value_i64(value, "sync switch")?;
            // A missing destination row is created from the value written, the
            // same way the write path builds its row (migration 30's defaults
            // are all off, so the other three flags stay off).
            let sql = format!(
                "INSERT INTO sync_switches (destination, {switch}) VALUES (?1, ?2) \
                 ON CONFLICT (destination) DO UPDATE SET {switch} = excluded.{switch}"
            );
            conn.execute(&sql, params![destination, flag])
                .map_err(db_error)?;
            Ok(())
        }
        SettingCell::AthleteDirection { destination } => {
            let word = value_str(value, "athlete value direction")?;
            conn.execute(
                "INSERT INTO sync_athlete_values (destination, direction) VALUES (?1, ?2) \
                 ON CONFLICT (destination) DO UPDATE SET direction = excluded.direction",
                params![destination, word],
            )
            .map_err(db_error)?;
            Ok(())
        }
        SettingCell::AthleteProposal { destination } => {
            if value.is_null() {
                conn.execute(
                    "DELETE FROM sync_athlete_value_proposals WHERE destination = ?1",
                    params![destination],
                )
                .map_err(db_error)?;
                return Ok(());
            }
            let ftp_w = value_i64(
                value
                    .get("ftpW")
                    .ok_or_else(|| corrupt("proposal payload", value))?,
                "proposal ftpW",
            )?;
            let source = value
                .get("source")
                .and_then(Value::as_str)
                .ok_or_else(|| corrupt("proposal payload", value))?;
            let fetched_at_ms = value_i64(
                value
                    .get("fetchedAtMs")
                    .ok_or_else(|| corrupt("proposal payload", value))?,
                "proposal fetchedAtMs",
            )?;
            let current_local_w = value_i64(
                value
                    .get("currentLocalW")
                    .ok_or_else(|| corrupt("proposal payload", value))?,
                "proposal currentLocalW",
            )?;
            let remote_updated_at_ms = match value.get("remoteUpdatedAtMs") {
                None | Some(Value::Null) => None,
                Some(other) => Some(value_i64(other, "proposal remoteUpdatedAtMs")?),
            };
            let declined = value_i64(
                value
                    .get("declined")
                    .ok_or_else(|| corrupt("proposal payload", value))?,
                "proposal declined",
            )?;
            conn.execute(
                "INSERT INTO sync_athlete_value_proposals \
                 (destination, ftp_w, source, fetched_at_ms, current_local_w, \
                  remote_updated_at_ms, declined) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
                 ON CONFLICT (destination) DO UPDATE SET ftp_w = excluded.ftp_w, \
                   source = excluded.source, fetched_at_ms = excluded.fetched_at_ms, \
                   current_local_w = excluded.current_local_w, \
                   remote_updated_at_ms = excluded.remote_updated_at_ms, \
                   declined = excluded.declined",
                params![
                    destination,
                    ftp_w,
                    source,
                    fetched_at_ms,
                    current_local_w,
                    remote_updated_at_ms,
                    declined
                ],
            )
            .map_err(db_error)?;
            Ok(())
        }
        SettingCell::FieldMapping { destination, field } => {
            // The row is created from the drawn defaults of the frame when it
            // does not exist yet (the write path's own rule), then the one
            // column is written.
            let defaults = FieldMapping::defaults(destination_of(destination)?);
            conn.execute(
                "INSERT OR IGNORE INTO sync_field_mapping \
                 (destination, name_source, name_enabled, description_source, \
                  description_enabled, privacy_source, privacy_enabled, \
                  sport_type_source, sport_type_enabled) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    destination,
                    defaults.name.source,
                    defaults.name.enabled,
                    defaults.description.source,
                    defaults.description.enabled,
                    defaults.privacy.source,
                    defaults.privacy.enabled,
                    defaults.sport_type.source,
                    defaults.sport_type.enabled,
                ],
            )
            .map_err(db_error)?;
            let sql = format!("UPDATE sync_field_mapping SET {field} = ?1 WHERE destination = ?2");
            let changed = match value {
                Value::String(text) => conn
                    .execute(&sql, params![text, destination])
                    .map_err(db_error)?,
                Value::Number(_) | Value::Bool(_) => {
                    let flag = value_i64(value, "field mapping flag")?;
                    conn.execute(&sql, params![flag, destination])
                        .map_err(db_error)?
                }
                other => return Err(corrupt("field mapping value", other)),
            };
            if changed != 1 {
                return Err(PortError::Store(
                    "cluster link state: the field mapping row is missing".to_string(),
                ));
            }
            Ok(())
        }
    }
}

/// The cell's value as canonical text — the old value of a replaced row
/// (plan §10.5). A `null` value (an unset max HR, a cleared proposal) has no
/// text, the same way the settings column read before this slice.
pub(crate) fn cell_text(conn: &Connection, cell: SettingCell) -> Result<Option<String>, PortError> {
    Ok(read_cell(conn, cell)?.and_then(|value| match value {
        Value::Null => None,
        other => Some(other.to_string()),
    }))
}

fn parse_cell(key: &str) -> Result<SettingCell, PortError> {
    setting_cell(key).ok_or_else(|| corrupt("setting key", key))
}

/// Read one replicated setting key's canonical payload bytes (`None` when the
/// row behind it does not exist).
pub(crate) fn setting_payload(conn: &Connection, key: &str) -> Result<Option<Vec<u8>>, PortError> {
    let cell = parse_cell(key)?;
    let Some(value) = read_cell(conn, cell)? else {
        return Ok(None);
    };
    Ok(Some(
        serde_json::to_vec(&value).map_err(|error| corrupt("setting payload", error))?,
    ))
}

/// The canonical text of one replicated setting key.
pub(crate) fn setting_text(conn: &Connection, key: &str) -> Result<Option<String>, PortError> {
    let cell = parse_cell(key)?;
    cell_text(conn, cell)
}

/// Write one replicated setting key raw from its payload bytes.
pub(crate) fn write_setting_payload(
    conn: &Connection,
    key: &str,
    payload: &[u8],
) -> Result<(), PortError> {
    let cell = parse_cell(key)?;
    let value: Value =
        serde_json::from_slice(payload).map_err(|error| corrupt("setting payload", error))?;
    write_cell(conn, cell, &value)
}

/// Stamp one replicated setting key as a local change inside an open
/// transaction (the write path's own call).
pub(crate) fn stamp_setting_key_in(
    conn: &Connection,
    key: &str,
    hlc: &Hlc,
) -> Result<(), PortError> {
    record_local_change_in(
        conn,
        EntityKind::Setting,
        key,
        hlc,
        sb_ports::ChangeOp::Upsert,
    )?;
    Ok(())
}

/// The own device id of `cluster_self` (`None` on a store that never joined a
/// cluster).
pub(crate) fn own_device_id_in(conn: &Connection) -> Result<Option<String>, PortError> {
    let id: Option<String> = conn
        .query_row(
            "SELECT device_id FROM cluster_self WHERE id = 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(db_error)?;
    Ok(id.filter(|id| !id.trim().is_empty()))
}

/// The display name of `cluster_self` (the fallback is the device id).
pub(crate) fn own_device_name_in(conn: &Connection, device_id: &str) -> Result<String, PortError> {
    let name: Option<String> = conn
        .query_row("SELECT name FROM cluster_self WHERE id = 1", [], |row| {
            row.get(0)
        })
        .optional()
        .map_err(db_error)?;
    Ok(name
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| device_id.to_string()))
}

/// Whether the link record of `destination` names this device as its owner.
pub(crate) fn owns_destination(conn: &Connection, destination: &str) -> Result<bool, PortError> {
    let Some(own) = own_device_id_in(conn)? else {
        return Ok(false);
    };
    Ok(link_record_in(conn, destination)?
        .map(|record| record.owned_by(&own))
        .unwrap_or(false))
}

fn link_record_row(
    destination: String,
    owner_device_id: Option<String>,
    owner_device_name: Option<String>,
    taken_at_ms: i64,
) -> LinkRecord {
    LinkRecord {
        destination,
        owner_device_id,
        owner_device_name,
        taken_at_ms,
    }
}

/// The link record of one destination (`None` when no record exists).
pub(crate) fn link_record_in(
    conn: &Connection,
    destination: &str,
) -> Result<Option<LinkRecord>, PortError> {
    let raw = conn
        .query_row(
            "SELECT destination, owner_device_id, owner_device_name, taken_at_ms \
             FROM cluster_link_state WHERE destination = ?1",
            params![destination],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            },
        )
        .optional()
        .map_err(db_error)?;
    Ok(raw.map(|(destination, owner_id, owner_name, taken)| {
        link_record_row(destination, owner_id, owner_name, taken)
    }))
}

/// Every link record of the store, ordered by destination.
pub(crate) fn link_records_in(conn: &Connection) -> Result<Vec<LinkRecord>, PortError> {
    let mut stmt = conn
        .prepare(
            "SELECT destination, owner_device_id, owner_device_name, taken_at_ms \
             FROM cluster_link_state ORDER BY destination ASC",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })
        .map_err(db_error)?;
    let mut out = Vec::new();
    for row in rows {
        let (destination, owner_id, owner_name, taken) = row.map_err(db_error)?;
        out.push(link_record_row(destination, owner_id, owner_name, taken));
    }
    Ok(out)
}

/// Validate the owner pair of a link record: both `None` (unowned) or both
/// set with a 32-character device id and a non-empty name (the table's CHECKs).
fn link_owner(payload: &Value) -> Result<(Option<String>, Option<String>), PortError> {
    let owner_id = payload
        .get("ownerDeviceId")
        .and_then(Value::as_str)
        .map(str::to_string);
    let owner_name = payload
        .get("ownerDeviceName")
        .and_then(Value::as_str)
        .map(str::to_string);
    match (owner_id, owner_name) {
        (None, None) => Ok((None, None)),
        (Some(id), Some(name)) => {
            if id.chars().count() != 32 {
                return Err(corrupt("owner device id", id));
            }
            if name.trim().is_empty() {
                return Err(corrupt("owner device name", name));
            }
            Ok((Some(id), Some(name)))
        }
        other => Err(corrupt("link owner pair", format!("{other:?}"))),
    }
}

/// Write the link row of one destination inside an open transaction.
pub(crate) fn write_link_row_in(
    conn: &Connection,
    destination: &str,
    owner_device_id: Option<&str>,
    owner_device_name: Option<&str>,
    taken_at_ms: i64,
) -> Result<(), PortError> {
    let changed = conn
        .execute(
            "INSERT INTO cluster_link_state \
             (destination, owner_device_id, owner_device_name, taken_at_ms) \
             VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT (destination) DO UPDATE SET \
               owner_device_id = excluded.owner_device_id, \
               owner_device_name = excluded.owner_device_name, \
               taken_at_ms = excluded.taken_at_ms",
            params![destination, owner_device_id, owner_device_name, taken_at_ms],
        )
        .map_err(db_error)?;
    if changed != 1 {
        return Err(PortError::Store(
            "cluster link state: the link row was not written".to_string(),
        ));
    }
    Ok(())
}

/// The link record of one destination as its JSON payload (plan §10.3).
pub(crate) fn link_payload(
    conn: &Connection,
    destination: &str,
) -> Result<Option<Vec<u8>>, PortError> {
    let Some(record) = link_record_in(conn, destination)? else {
        return Ok(None);
    };
    let payload = json!({
        "ownerDeviceId": record.owner_device_id,
        "ownerDeviceName": record.owner_device_name,
        "takenAtMs": record.taken_at_ms,
    });
    Ok(Some(
        serde_json::to_vec(&payload).map_err(|error| corrupt("link payload", error))?,
    ))
}

/// The link record of one destination as text (the old value of a replaced
/// row — the link never writes one).
pub(crate) fn link_text(conn: &Connection, destination: &str) -> Result<Option<String>, PortError> {
    Ok(link_payload(conn, destination)?.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()))
}

/// Apply one foreign link record of `destination` inside an open transaction
/// (plan §10.5, §10.6 point 1): the row is replaced raw, and a record that
/// does **not** name this device releases this device's credential row and
/// queue rows of that destination in the same transaction. Every ride,
/// `ride_sync_state` row, audit row and setting stays.
pub(crate) fn apply_link_record_in(
    conn: &Connection,
    destination: &str,
    payload: &[u8],
    own_device_id: &str,
) -> Result<(), PortError> {
    let value: Value =
        serde_json::from_slice(payload).map_err(|error| corrupt("link payload", error))?;
    let (owner_id, owner_name) = link_owner(&value)?;
    let taken_at_ms = value
        .get("takenAtMs")
        .map(|taken| value_i64(taken, "link takenAtMs"))
        .transpose()?
        .ok_or_else(|| corrupt("link payload", "takenAtMs missing"))?;
    write_link_row_in(
        conn,
        destination,
        owner_id.as_deref(),
        owner_name.as_deref(),
        taken_at_ms,
    )?;
    if owner_id.as_deref() != Some(own_device_id) {
        conn.execute(
            "DELETE FROM sync_credentials WHERE destination = ?1",
            params![destination],
        )
        .map_err(db_error)?;
        conn.execute(
            "DELETE FROM sync_queue WHERE destination = ?1",
            params![destination],
        )
        .map_err(db_error)?;
    }
    Ok(())
}

/// Seed the link record of every destination this device holds a `saved`
/// credential for (plan §10.4): the pre-cluster uploader is the first owner,
/// stamped with the origin HLC `(0, 0, device_id)`. Answers how many rows were
/// written.
pub(crate) fn seed_link_records_in(conn: &Connection, device_id: &str) -> Result<u32, PortError> {
    let name = own_device_name_in(conn, device_id)?;
    let mut stmt = conn
        .prepare(
            "SELECT destination, saved_at_ms FROM sync_credentials \
             WHERE state = 'saved' ORDER BY destination ASC",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })
        .map_err(db_error)?;
    let mut saved: Vec<(String, i64)> = Vec::new();
    for row in rows {
        saved.push(row.map_err(db_error)?);
    }
    let origin = Hlc {
        phys_ms: 0,
        logical: 0,
        device_id: device_id.to_string(),
    };
    let mut written = 0u32;
    for (destination, saved_at_ms) in saved {
        let has_meta: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM cluster_replication_meta \
                 WHERE entity_kind = 'link' AND entity_id = ?1",
                params![destination],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if has_meta.is_some() {
            continue;
        }
        write_link_row_in(
            conn,
            &destination,
            Some(device_id),
            Some(&name),
            saved_at_ms.max(0),
        )?;
        let seq: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(seq), 0) + 1 FROM \
                 (SELECT local_seq AS seq FROM cluster_replication_meta \
                  UNION ALL SELECT local_seq AS seq FROM cluster_replication_tombstones)",
                [],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        conn.execute(
            "INSERT INTO cluster_replication_meta \
             (entity_kind, entity_id, hlc_phys_ms, hlc_logical, origin_device_id, local_seq) \
             VALUES ('link', ?1, ?2, ?3, ?4, ?5)",
            params![
                destination,
                origin.phys_ms as i64,
                i64::from(origin.logical),
                origin.device_id,
                seq
            ],
        )
        .map_err(db_error)?;
        written += 1;
    }
    Ok(written)
}

/// The key of one converged upload record: `<ride_id>@<destination>`.
pub(crate) fn upload_entity_id(ride_id: &str, destination: &str) -> String {
    format!("{ride_id}@{destination}")
}

/// Split an upload record key back into `(ride_id, destination)`.
pub(crate) fn upload_parts(entity_id: &str) -> Option<(String, String)> {
    let (ride_id, destination) = entity_id.rsplit_once('@')?;
    if ride_id.trim().is_empty() || !FIELD_DESTINATIONS.contains(&destination) {
        return None;
    }
    Some((ride_id.to_string(), destination.to_string()))
}

/// The converged upload state of `(ride_id, destination)` as its JSON payload
/// (plan §10.3): `None` while no `ride_sync_state` row exists.
pub(crate) fn upload_payload(
    conn: &Connection,
    entity_id: &str,
) -> Result<Option<Vec<u8>>, PortError> {
    let Some((ride_id, destination)) = upload_parts(entity_id) else {
        return Ok(None);
    };
    let raw = conn
        .query_row(
            "SELECT state, remote_id, uploaded_at_epoch_ms, content_hash \
             FROM ride_sync_state WHERE ride_id = ?1 AND destination = ?2",
            params![ride_id, destination],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, Option<i64>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            },
        )
        .optional()
        .map_err(db_error)?;
    let Some((state, remote_id, uploaded_at, content_hash)) = raw else {
        return Ok(None);
    };
    let payload = json!({
        "state": state,
        "remoteId": remote_id,
        "uploadedAtEpochMs": uploaded_at,
        "contentHash": content_hash,
    });
    Ok(Some(
        serde_json::to_vec(&payload).map_err(|error| corrupt("upload payload", error))?,
    ))
}

/// The upload record of `entity_id` as text (the old value of a replaced row
/// — an upload record never writes one).
pub(crate) fn upload_text(conn: &Connection, entity_id: &str) -> Result<Option<String>, PortError> {
    Ok(upload_payload(conn, entity_id)?.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()))
}

/// Apply one foreign upload record inside an open transaction (plan §10.4,
/// §10.5): the four converging columns of `ride_sync_state` are written raw,
/// the local attempt columns stay, and `updated_at_ms` takes `now_ms`. The
/// row is created when this device has none.
pub(crate) fn apply_upload_record_in(
    conn: &Connection,
    entity_id: &str,
    payload: &[u8],
    now_ms: i64,
) -> Result<(), PortError> {
    let Some((ride_id, destination)) = upload_parts(entity_id) else {
        return Err(corrupt("upload entity id", entity_id));
    };
    let value: Value =
        serde_json::from_slice(payload).map_err(|error| corrupt("upload payload", error))?;
    let state = value
        .get("state")
        .and_then(Value::as_str)
        .ok_or_else(|| corrupt("upload payload", "state missing"))?;
    let remote_id = value.get("remoteId").and_then(Value::as_str);
    let uploaded_at = match value.get("uploadedAtEpochMs") {
        None | Some(Value::Null) => None,
        Some(other) => Some(value_i64(other, "upload uploadedAtEpochMs")?),
    };
    let content_hash = value.get("contentHash").and_then(Value::as_str);
    conn.execute(
        "INSERT INTO ride_sync_state \
         (ride_id, destination, state, remote_id, uploaded_at_epoch_ms, content_hash, updated_at_ms) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
         ON CONFLICT (ride_id, destination) DO UPDATE SET state = excluded.state, \
           remote_id = excluded.remote_id, \
           uploaded_at_epoch_ms = excluded.uploaded_at_epoch_ms, \
           content_hash = excluded.content_hash, updated_at_ms = excluded.updated_at_ms",
        params![ride_id, destination, state, remote_id, uploaded_at, content_hash, now_ms],
    )
    .map_err(db_error)?;
    Ok(())
}

/// Stamp the converged upload state of `(ride_id, destination)` as a local
/// change — **only** on the owner of that destination (plan §10.7: a
/// non-owner never stamps an `upload` record).
pub(crate) fn stamp_upload_in(
    conn: &Connection,
    ride_id: &str,
    destination: &str,
    hlc: &Hlc,
) -> Result<(), PortError> {
    if !owns_destination(conn, destination)? {
        return Ok(());
    }
    let entity_id = upload_entity_id(ride_id, destination);
    record_local_change_in(
        conn,
        EntityKind::Upload,
        &entity_id,
        hlc,
        sb_ports::ChangeOp::Upsert,
    )?;
    Ok(())
}

/// `set_credential` is the connect **and** the takeover (plan §10.3, §10.4):
/// the stored credential writes this device's link record with a fresh HLC so
/// the newer ownership record travels to every peer.
pub(crate) fn write_own_link_in(
    conn: &Connection,
    destination: &str,
    device_id: &str,
    taken_at_ms: i64,
    hlc: &Hlc,
) -> Result<(), PortError> {
    let name = own_device_name_in(conn, device_id)?;
    write_link_row_in(conn, destination, Some(device_id), Some(&name), taken_at_ms)?;
    record_local_change_in(
        conn,
        EntityKind::Link,
        destination,
        hlc,
        sb_ports::ChangeOp::Upsert,
    )?;
    Ok(())
}

/// `disconnect` releases the link (plan §10.3): an **unowned** link payload
/// with a fresh HLC, never a delete record. A device that holds no link record
/// and is not the owner writes nothing — releasing another device's ownership
/// is not this device's call.
pub(crate) fn release_own_link_in(
    conn: &Connection,
    destination: &str,
    device_id: &str,
    taken_at_ms: i64,
    hlc: &Hlc,
) -> Result<(), PortError> {
    let existing = link_record_in(conn, destination)?;
    let may_release = match &existing {
        None => true,
        Some(record) => record.owned_by(device_id),
    };
    if !may_release {
        return Ok(());
    }
    write_link_row_in(conn, destination, None, None, taken_at_ms)?;
    record_local_change_in(
        conn,
        EntityKind::Link,
        destination,
        hlc,
        sb_ports::ChangeOp::Upsert,
    )?;
    Ok(())
}

/// The upload destinations this device owns **and** has `ride_upload` switched
/// on for (plan §10.7): the owner-only uploader's queue loop runs over these.
pub(crate) fn owned_upload_destinations(
    conn: &Connection,
) -> Result<Vec<SyncDestination>, PortError> {
    let mut out = Vec::new();
    for word in FIELD_DESTINATIONS {
        if !owns_destination(conn, word)? {
            continue;
        }
        let flag: Option<i64> = conn
            .query_row(
                "SELECT ride_upload FROM sync_switches WHERE destination = ?1",
                params![word],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if flag != Some(1) {
            continue;
        }
        out.push(destination_of(word)?);
    }
    Ok(out)
}

/// Destinations whose link record does not name `own_device_id` while a
/// credential record is still stored here (plan §10.6 point 4).
pub(crate) fn links_to_release_in(
    conn: &Connection,
    own_device_id: &str,
) -> Result<Vec<String>, PortError> {
    let mut stmt = conn
        .prepare(
            "SELECT c.destination FROM sync_credentials c \
             LEFT JOIN cluster_link_state l ON l.destination = c.destination \
             WHERE l.owner_device_id IS NULL OR l.owner_device_id <> ?1 \
             ORDER BY c.destination ASC",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map(params![own_device_id], |row| row.get::<_, String>(0))
        .map_err(db_error)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(db_error)?);
    }
    Ok(out)
}

/// Delete the credential record and the queue rows of one released
/// destination — the database half of the release; the keystore deletion runs
/// first (plan §10.6 point 4).
pub(crate) fn release_link_destination_in(
    conn: &Connection,
    destination: &str,
) -> Result<(), PortError> {
    conn.execute(
        "DELETE FROM sync_credentials WHERE destination = ?1",
        params![destination],
    )
    .map_err(db_error)?;
    conn.execute(
        "DELETE FROM sync_queue WHERE destination = ?1",
        params![destination],
    )
    .map_err(db_error)?;
    Ok(())
}

/// The setting keys of §10.3 that have a row in the store right now (what
/// `seed_missing_meta` stamps once, plan §10.4).
pub(crate) fn present_setting_keys(conn: &Connection) -> Result<Vec<String>, PortError> {
    let mut keys = Vec::new();
    for key in REPLICATED_SETTING_KEYS {
        if read_cell(conn, parse_cell(key)?)?.is_some() {
            keys.push(key.to_string());
        }
    }
    let mut with_rows: Vec<String> = Vec::new();
    for destination in SYNC_DESTINATIONS {
        let has_row: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM sync_switches WHERE destination = ?1",
                params![destination],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if has_row.is_some() {
            for switch in SWITCH_COLUMNS {
                with_rows.push(format!("sync_switches.{destination}.{switch}"));
            }
        }
        let has_values: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM sync_athlete_values WHERE destination = ?1",
                params![destination],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if has_values.is_some() {
            with_rows.push(format!("sync_athlete_values.{destination}.direction"));
        }
        let has_proposal: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM sync_athlete_value_proposals WHERE destination = ?1",
                params![destination],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if has_proposal.is_some() {
            with_rows.push(format!("sync_athlete_values.{destination}.proposal"));
        }
    }
    for destination in FIELD_DESTINATIONS {
        let has_row: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM sync_field_mapping WHERE destination = ?1",
                params![destination],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if has_row.is_some() {
            for field in FIELD_MAPPING_COLUMNS {
                with_rows.push(format!("sync_field_mapping.{destination}.{field}"));
            }
        }
    }
    keys.extend(with_rows);
    Ok(keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cluster_replication::SETTING_COLUMNS;

    #[test]
    fn the_setting_key_set_is_closed_and_every_listed_key_resolves() {
        for key in REPLICATED_SETTING_KEYS {
            assert!(setting_cell(key).is_some(), "{key}");
        }
        for key in SYNC_SWITCH_KEYS {
            assert!(
                matches!(setting_cell(key), Some(SettingCell::SyncSwitch { .. })),
                "{key}"
            );
        }
        for key in SYNC_ATHLETE_VALUE_KEYS {
            assert!(
                matches!(
                    setting_cell(key),
                    Some(
                        SettingCell::AthleteDirection { .. } | SettingCell::AthleteProposal { .. }
                    )
                ),
                "{key}"
            );
        }
        for key in SYNC_FIELD_MAPPING_KEYS {
            assert!(
                matches!(setting_cell(key), Some(SettingCell::FieldMapping { .. })),
                "{key}"
            );
        }
        for unknown in [
            "remembered_devices",
            "last_ridden",
            "library_seed",
            "sync_switches.wahoo.metadata",
            "sync_switches.intervals.unknown",
            "sync_athlete_values.intervals.pushed",
            "sync_field_mapping.garmin.name_source",
            "sync_field_mapping.intervals.unknown",
            "",
        ] {
            assert!(setting_cell(unknown).is_none(), "{unknown}");
        }
        // The scalar list is the ten documented columns plus the three keys
        // of this slice; SETTING_COLUMNS stays the ten.
        assert_eq!(SCALAR_SETTING_COLUMNS[..10], SETTING_COLUMNS);
        assert_eq!(SCALAR_SETTING_COLUMNS[10], "retention_policy");
        assert_eq!(
            TABLE_SETTING_KEYS,
            ["source_priority", "trainer_gear_watts"]
        );
        assert_eq!(REPLICATED_SETTING_KEYS.len(), 13);
    }
}
