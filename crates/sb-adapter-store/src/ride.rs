//! The SQLite ride-record adapter (BE-03, Q20, ADR-0004, ADR-0007).
//!
//! One ride is one header row plus its device list, role assignment,
//! intervention rows, gap marks, connection-log rows and sample rows
//! (migration 2 on). The tables are insert-only — the schema's triggers refuse
//! every UPDATE and DELETE — and one `RideLogPort::append`, `open_ride` or
//! `append_intervention` call is one SQLite transaction that returns after
//! commit (`synchronous = FULL`). `finalise` records the ride in the
//! insert-only `ride_finalisations` table (migration 13, BE-27) once and,
//! when the header carries a max HR, writes the five `ride_hr_zone_times`
//! rows of Q35 = b (migration 16, BE-39) in the same transaction;
//! `unfinished_ride` is the newest header without such a row. A corrupt or
//! future-versioned header is a loud [`PortError::Store`], never a silent read.

use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use sb_domain::{
    Block, CADENCE_MAX_RPM, CADENCE_MIN_RPM, ConnectionLogEntry, ControlMode, DeviceId, DeviceRole,
    EndedBy, GapCause, HrSample, HrZoneTime, InterventionKind, MAX_REPEATS, MIN_REPEATS,
    MaxHrSource, Metric, Millis, Plan, PlanChecksum, RIDE_RECORD_SCHEMA_VERSION, RideDevice,
    RideGap, RideHeader, RideId, RideIntervention, RidePlanSnapshot, RideRecord, SCALE_MAX_N,
    SCALE_MIN_N, SCALE_STEP_MAX_D, SCALE_STEP_MIN_D, Sample, SegmentKind, SourceId,
    StartModeSource, Target, TargetSpec, Watt, WorkoutId, ride_export, ride_hr_zone_times,
    summarize_ride,
};
use sb_ports::{Committed, Finalised, PortError, RideLogPort};

use crate::db::{SqliteStore, db_error};

const SELECT_HEADER: &str = "SELECT ride_id, schema_version, started_at_ms, base_ftp_w, \
     start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, max_hr_source, \
     start_mode, start_mode_source, free_ride, plan_checksum FROM ride_headers WHERE ride_id = ?1";

/// The header read of the migration-15 backfill: migration 15 runs before
/// migration 16 has added the `max_hr_source` column, so a current-schema
/// SELECT would name a column the database does not have yet.
const SELECT_HEADER_BEFORE_MIGRATION_16: &str = "SELECT ride_id, schema_version, started_at_ms, \
     base_ftp_w, start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
     start_mode_source, free_ride, plan_checksum FROM ride_headers WHERE ride_id = ?1";

const INSERT_HEADER: &str = "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, \
     base_ftp_w, start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, max_hr_source, \
     start_mode, start_mode_source, free_ride, plan_checksum) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)";

const INSERT_DEVICE: &str = "INSERT INTO ride_devices (ride_id, ordinal, device_id, device_name) \
     VALUES (?1, ?2, ?3, ?4)";

const INSERT_ROLE: &str = "INSERT INTO ride_device_roles (ride_id, device_id, ordinal, role) \
     VALUES (?1, ?2, ?3, ?4)";

const INSERT_SAMPLE: &str = "INSERT INTO ride_samples (ride_id, seq, at_ms, device_id, metric, \
     power_w, cadence_rpm, heart_rate_bpm, speed_kmh) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)";

const INSERT_INTERVENTION: &str = "INSERT INTO ride_interventions (ride_id, at_ms, block_index, \
     kind, lead_in_ms, to_mode, step_count, effective_ftp_w, ended_by, source_metric, \
     from_device_id, to_device_id) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)";

const SELECT_SAMPLE: &str = "SELECT seq, at_ms, device_id, metric, power_w, cadence_rpm, \
     heart_rate_bpm, speed_kmh FROM ride_samples WHERE ride_id = ?1 ORDER BY seq";

const SELECT_INTERVENTION: &str = "SELECT at_ms, block_index, kind, lead_in_ms, to_mode, \
     step_count, effective_ftp_w, ended_by, source_metric, from_device_id, to_device_id \
     FROM ride_interventions WHERE ride_id = ?1 ORDER BY id";

const INSERT_GAP: &str = "INSERT INTO ride_gaps (ride_id, source_device_id, source_metric, \
     start_ms, end_ms, cause, expected_period_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";

const SELECT_GAP: &str = "SELECT source_device_id, source_metric, start_ms, end_ms, cause, \
     expected_period_ms FROM ride_gaps WHERE ride_id = ?1 ORDER BY id";

const INSERT_CONNECTION_ENTRY: &str =
    "INSERT INTO ride_connection_log (ride_id, at_ms, kind, fields) VALUES (?1, ?2, ?3, ?4)";

const SELECT_CONNECTION_ENTRY: &str =
    "SELECT at_ms, kind, fields FROM ride_connection_log WHERE ride_id = ?1 ORDER BY id";

/// The unfinished ride (BE-27): the newest header without a finalisation row.
const SELECT_UNFINISHED_RIDE: &str = "SELECT h.ride_id FROM ride_headers h \
     LEFT JOIN ride_finalisations f ON f.ride_id = h.ride_id \
     WHERE f.ride_id IS NULL ORDER BY h.started_at_ms DESC, h.ride_id DESC LIMIT 1";

const INSERT_FINALISATION: &str = "INSERT INTO ride_finalisations (ride_id, ended_at_ms, \
     duration_ms, work_kj, avg_power_w, finalised_seq, content_hash, finalised_at_ms) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) ON CONFLICT (ride_id) DO NOTHING";

const SELECT_FINALISATION: &str = "SELECT ended_at_ms, duration_ms, work_kj, avg_power_w, \
     finalised_seq, content_hash, finalised_at_ms FROM ride_finalisations WHERE ride_id = ?1";

const INSERT_HR_ZONE_TIME: &str = "INSERT INTO ride_hr_zone_times (ride_id, zone_index, \
     duration_ms) VALUES (?1, ?2, ?3)";

const SELECT_HR_ZONE_TIMES: &str = "SELECT zone_index, duration_ms FROM ride_hr_zone_times \
     WHERE ride_id = ?1 ORDER BY zone_index";

const SELECT_FINALISED_RIDES_WITH_MAX_HR: &str = "SELECT h.ride_id, h.max_hr_bpm \
     FROM ride_headers h JOIN ride_finalisations f ON f.ride_id = h.ride_id \
     WHERE h.max_hr_bpm IS NOT NULL ORDER BY h.ride_id";

const INSERT_PLAN: &str = "INSERT INTO ride_plans (ride_id, workout_id, workout_name, \
     repeat_count, total_duration_s, plan_checksum) VALUES (?1, ?2, ?3, ?4, ?5, ?6)";

const INSERT_PLAN_BLOCK: &str = "INSERT INTO ride_plan_blocks (ride_id, ordinal, label, kind, \
     duration_s, target_kind, from_kind, from_value, to_kind, to_value, cadence_rpm) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)";

const SELECT_PLAN: &str = "SELECT workout_id, workout_name, repeat_count, total_duration_s, \
     plan_checksum FROM ride_plans WHERE ride_id = ?1";

const SELECT_PLAN_BLOCKS: &str = "SELECT ordinal, label, kind, duration_s, target_kind, \
     from_kind, from_value, to_kind, to_value, cadence_rpm \
     FROM ride_plan_blocks WHERE ride_id = ?1 ORDER BY ordinal";

const SELECT_ENDED_RIDES: &str = "SELECT DISTINCT h.ride_id FROM ride_headers h \
     JOIN ride_interventions i ON i.ride_id = h.ride_id AND i.kind = 'ended_by' \
     ORDER BY h.started_at_ms, h.ride_id";

fn corrupt(column: &str, value: impl std::fmt::Display) -> PortError {
    PortError::Store(format!("corrupt ride record {column}: {value}"))
}

fn metric_word(metric: Metric) -> &'static str {
    match metric {
        Metric::Power => "power",
        Metric::Cadence => "cadence",
        Metric::HeartRate => "heart_rate",
        Metric::Speed => "speed",
    }
}

fn parse_metric(value: &str) -> Option<Metric> {
    match value {
        "power" => Some(Metric::Power),
        "cadence" => Some(Metric::Cadence),
        "heart_rate" => Some(Metric::HeartRate),
        "speed" => Some(Metric::Speed),
        _ => None,
    }
}

fn parse_device_id(column: &str, value: Option<String>) -> Result<Option<DeviceId>, PortError> {
    match value {
        None => Ok(None),
        Some(id) if id.trim().is_empty() => Err(corrupt(column, "empty")),
        Some(id) => Ok(Some(DeviceId::new(id))),
    }
}

fn u64_to_i64(value: u64, column: &str) -> Result<i64, PortError> {
    i64::try_from(value).map_err(|_| PortError::Store(format!("ride record {column} is too large")))
}

fn watt_from_i64(column: &str, value: i64) -> Result<Watt, PortError> {
    let value = u16::try_from(value).map_err(|_| corrupt(column, value))?;
    Watt::new(value).map_err(|_| corrupt(column, value))
}

fn scale_from_i64(column: &str, value: i64) -> Result<i16, PortError> {
    let value = i16::try_from(value).map_err(|_| corrupt(column, value))?;
    if !(SCALE_MIN_N..=SCALE_MAX_N).contains(&value) {
        return Err(corrupt(column, value));
    }
    Ok(value)
}

/// A `ScaleStep` intervention's `step_count` is the ride's own step count
/// `d = n - n0`, not the scale offset `n` the header carries: both `n` and
/// `n0` lie in `SCALE_MIN_N..=SCALE_MAX_N`, so a legitimate `d` reaches
/// `-150..=150` (WKT-19, §8.9).
fn scale_step_from_i64(column: &str, value: i64) -> Result<i16, PortError> {
    let value = i16::try_from(value).map_err(|_| corrupt(column, value))?;
    if !(SCALE_STEP_MIN_D..=SCALE_STEP_MAX_D).contains(&value) {
        return Err(corrupt(column, value));
    }
    Ok(value)
}

fn flag_from_i64(column: &str, value: i64) -> Result<u8, PortError> {
    u8::try_from(value)
        .ok()
        .filter(|v| *v > 0)
        .ok_or_else(|| corrupt(column, value))
}

fn u8_from_i64(column: &str, value: i64) -> Result<u8, PortError> {
    u8::try_from(value).map_err(|_| corrupt(column, value))
}

/// Whole km/h: the column's CHECK bounds it to 0..=255, the domain field is a
/// `u16` because that is what the port delivers (`SampleTick.speed_kmh`).
fn u16_from_i64(column: &str, value: i64) -> Result<u16, PortError> {
    u16::try_from(value).map_err(|_| corrupt(column, value))
}

impl SqliteStore {
    /// Whether the ride's header row exists — the precondition every ride
    /// write (samples, interventions, gap marks) checks first.
    fn ride_is_opened(&self, ride: &RideId) -> Result<bool, PortError> {
        Ok(self
            .conn()
            .query_row(
                "SELECT 1 FROM ride_headers WHERE ride_id = ?1",
                [ride.as_str()],
                |row| row.get::<_, i64>(0),
            )
            .optional()
            .map_err(db_error)?
            .is_some())
    }

    /// `with_max_hr_source` is false only inside the migration-15 backfill,
    /// which runs before migration 16 has added the column.
    fn read_header_variant(
        &self,
        ride: &RideId,
        with_max_hr_source: bool,
    ) -> Result<Option<RideHeader>, PortError> {
        let sql = if with_max_hr_source {
            SELECT_HEADER
        } else {
            SELECT_HEADER_BEFORE_MIGRATION_16
        };
        let raw = self
            .conn()
            .query_row(sql, [ride.as_str()], |row| {
                if with_max_hr_source {
                    Ok(RawHeader {
                        ride_id: row.get(0)?,
                        schema_version: row.get(1)?,
                        started_at_ms: row.get(2)?,
                        base_ftp_w: row.get(3)?,
                        start_scale_n: row.get(4)?,
                        step_count: row.get(5)?,
                        effective_ftp_w: row.get(6)?,
                        zone_model: row.get(7)?,
                        max_hr_bpm: row.get(8)?,
                        max_hr_source: row.get(9)?,
                        start_mode: row.get(10)?,
                        start_mode_source: row.get(11)?,
                        free_ride: row.get(12)?,
                        plan_checksum: row.get(13)?,
                    })
                } else {
                    Ok(RawHeader {
                        ride_id: row.get(0)?,
                        schema_version: row.get(1)?,
                        started_at_ms: row.get(2)?,
                        base_ftp_w: row.get(3)?,
                        start_scale_n: row.get(4)?,
                        step_count: row.get(5)?,
                        effective_ftp_w: row.get(6)?,
                        zone_model: row.get(7)?,
                        max_hr_bpm: row.get(8)?,
                        max_hr_source: None,
                        start_mode: row.get(9)?,
                        start_mode_source: row.get(10)?,
                        free_ride: row.get(11)?,
                        plan_checksum: row.get(12)?,
                    })
                }
            })
            .optional()
            .map_err(db_error)?;
        let Some(raw) = raw else {
            return Ok(None);
        };
        let mut header = raw.into_header()?;
        header.devices = self.read_devices(ride)?;
        Ok(Some(header))
    }

    fn read_devices(&self, ride: &RideId) -> Result<Vec<RideDevice>, PortError> {
        let mut stmt = self
            .conn()
            .prepare(
                "SELECT device_id, device_name FROM ride_devices WHERE ride_id = ?1 ORDER BY ordinal",
            )
            .map_err(db_error)?;
        let rows = stmt
            .query_map([ride.as_str()], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(db_error)?;
        let mut devices = Vec::new();
        for row in rows {
            let (device_id, name) = row.map_err(db_error)?;
            if device_id.trim().is_empty() {
                return Err(corrupt("ride_devices.device_id", "empty"));
            }
            let mut role_stmt = self
                .conn()
                .prepare(
                    "SELECT role FROM ride_device_roles WHERE ride_id = ?1 AND device_id = ?2 \
                     ORDER BY ordinal",
                )
                .map_err(db_error)?;
            let role_rows = role_stmt
                .query_map(params![ride.as_str(), device_id.as_str()], |row| {
                    row.get::<_, String>(0)
                })
                .map_err(db_error)?;
            let mut roles = Vec::new();
            for role in role_rows {
                let word = role.map_err(db_error)?;
                let parsed = DeviceRole::parse(&word)
                    .ok_or_else(|| corrupt("ride_device_roles.role", &word))?;
                roles.push(parsed);
            }
            devices.push(RideDevice {
                device: DeviceId::new(device_id),
                name,
                roles,
            });
        }
        Ok(devices)
    }

    fn read_interventions(&self, ride: &RideId) -> Result<Vec<RideIntervention>, PortError> {
        let mut stmt = self.conn().prepare(SELECT_INTERVENTION).map_err(db_error)?;
        let rows = stmt
            .query_map([ride.as_str()], |row| {
                Ok(RawIntervention {
                    at_ms: row.get(0)?,
                    block_index: row.get(1)?,
                    kind: row.get(2)?,
                    lead_in_ms: row.get(3)?,
                    to_mode: row.get(4)?,
                    step_count: row.get(5)?,
                    effective_ftp_w: row.get(6)?,
                    ended_by: row.get(7)?,
                    source_metric: row.get(8)?,
                    from_device_id: row.get(9)?,
                    to_device_id: row.get(10)?,
                })
            })
            .map_err(db_error)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(db_error)?.into_intervention()?);
        }
        Ok(out)
    }

    fn read_gaps(&self, ride: &RideId) -> Result<Vec<RideGap>, PortError> {
        let mut stmt = self.conn().prepare(SELECT_GAP).map_err(db_error)?;
        let rows = stmt
            .query_map([ride.as_str()], |row| {
                Ok(RawGap {
                    source_device_id: row.get(0)?,
                    source_metric: row.get(1)?,
                    start_ms: row.get(2)?,
                    end_ms: row.get(3)?,
                    cause: row.get(4)?,
                    expected_period_ms: row.get(5)?,
                })
            })
            .map_err(db_error)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(db_error)?.into_gap()?);
        }
        Ok(out)
    }

    fn read_connection_log(&self, ride: &RideId) -> Result<Vec<ConnectionLogEntry>, PortError> {
        let mut stmt = self
            .conn()
            .prepare(SELECT_CONNECTION_ENTRY)
            .map_err(db_error)?;
        let rows = stmt
            .query_map([ride.as_str()], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(db_error)?;
        let mut out = Vec::new();
        for row in rows {
            let (at_ms, kind, fields) = row.map_err(db_error)?;
            let entry =
                ConnectionLogEntry::from_stored_parts(at_ms, &kind, &fields).ok_or_else(|| {
                    PortError::Store(format!(
                        "corrupt ride record ride_connection_log: {kind} row {fields:?}"
                    ))
                })?;
            out.push(entry);
        }
        Ok(out)
    }

    /// Read the stored executed plan of a ride (BE-29, BE-27, DATA-01): the
    /// snapshot of the plan and its block queue, rebuilt from the typed
    /// tables. `None` for a free ride and for a record written before the plan
    /// was persisted (Q31 = a). A stored plan whose checksum does not equal the
    /// header's `plan_checksum`, a corrupt block row or a snapshot that fails
    /// its own validation is a loud store error, never a best-effort read.
    fn read_plan(
        &self,
        ride: &RideId,
        header: &RideHeader,
    ) -> Result<Option<RidePlanSnapshot>, PortError> {
        let raw = self
            .conn()
            .query_row(SELECT_PLAN, [ride.as_str()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<i64>>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })
            .optional()
            .map_err(db_error)?;
        let Some((workout_id, name, repeat_count, total_duration_s, stored_checksum)) = raw else {
            return Ok(None);
        };
        let header_checksum = header.plan_checksum.ok_or_else(|| {
            corrupt(
                "ride_plans",
                "a plan is stored for a header without plan_checksum",
            )
        })?;
        let stored_checksum = PlanChecksum::parse(&stored_checksum)
            .ok_or_else(|| corrupt("ride_plans.plan_checksum", &stored_checksum))?;
        if stored_checksum != header_checksum {
            return Err(corrupt(
                "ride_plans.plan_checksum",
                format!("{stored_checksum} != header plan_checksum {header_checksum}"),
            ));
        }
        if header.free_ride {
            return Err(corrupt("ride_plans", "a free ride carries no plan"));
        }
        let workout_id = WorkoutId::new(workout_id.clone())
            .map_err(|_| corrupt("ride_plans.workout_id", &workout_id))?;
        let repeat_count = repeat_count
            .map(|value| {
                let count =
                    u16::try_from(value).map_err(|_| corrupt("ride_plans.repeat_count", value))?;
                if !(MIN_REPEATS..=MAX_REPEATS).contains(&count) {
                    return Err(corrupt("ride_plans.repeat_count", value));
                }
                Ok(count)
            })
            .transpose()?;
        let total_duration_s = u32::try_from(total_duration_s)
            .map_err(|_| corrupt("ride_plans.total_duration_s", total_duration_s))?;

        let mut stmt = self.conn().prepare(SELECT_PLAN_BLOCKS).map_err(db_error)?;
        let rows = stmt
            .query_map([ride.as_str()], |row| {
                Ok(RawPlanBlock {
                    ordinal: row.get(0)?,
                    label: row.get(1)?,
                    kind: row.get(2)?,
                    duration_s: row.get(3)?,
                    target_kind: row.get(4)?,
                    from_kind: row.get(5)?,
                    from_value: row.get(6)?,
                    to_kind: row.get(7)?,
                    to_value: row.get(8)?,
                    cadence_rpm: row.get(9)?,
                })
            })
            .map_err(db_error)?;
        let mut blocks = Vec::new();
        for row in rows {
            let raw = row.map_err(db_error)?;
            let position = blocks.len();
            blocks.push(raw.into_block(position)?);
        }
        let derived_duration_s: u32 = blocks.iter().map(|block| block.duration_s).sum();
        if derived_duration_s != total_duration_s {
            return Err(corrupt(
                "ride_plans.total_duration_s",
                format!("{total_duration_s} != sum of blocks {derived_duration_s}"),
            ));
        }
        let plan = Plan {
            workout_id,
            name,
            repeat_count,
            blocks,
            total_duration_s,
        };
        if plan.checksum() != header_checksum {
            return Err(corrupt(
                "ride_plans",
                format!(
                    "plan checksum {} does not match header plan_checksum {header_checksum}",
                    plan.checksum()
                ),
            ));
        }
        Ok(Some({
            let snapshot = RidePlanSnapshot::from_plan(&plan);
            snapshot
                .validate()
                .map_err(|error| corrupt("ride_plans", error))?;
            snapshot
        }))
    }
}

/// One `ride_plan_blocks` row as read.
struct RawPlanBlock {
    ordinal: i64,
    label: String,
    kind: String,
    duration_s: i64,
    target_kind: String,
    from_kind: String,
    from_value: i64,
    to_kind: Option<String>,
    to_value: Option<i64>,
    cadence_rpm: Option<i64>,
}

impl RawPlanBlock {
    fn into_block(self, position: usize) -> Result<Block, PortError> {
        let index = usize::try_from(self.ordinal)
            .map_err(|_| corrupt("ride_plan_blocks.ordinal", self.ordinal))?;
        if index != position {
            return Err(corrupt(
                "ride_plan_blocks.ordinal",
                format!("expected {position}, got {index}"),
            ));
        }
        let kind = parse_segment_kind(&self.kind)
            .ok_or_else(|| corrupt("ride_plan_blocks.kind", &self.kind))?;
        let duration_s = u32::try_from(self.duration_s)
            .ok()
            .filter(|seconds| *seconds > 0)
            .ok_or_else(|| corrupt("ride_plan_blocks.duration_s", self.duration_s))?;
        let from = parse_plan_target(
            "ride_plan_blocks.from_value",
            &self.from_kind,
            self.from_value,
        )?;
        let target = match (self.target_kind.as_str(), self.to_kind, self.to_value) {
            ("power", None, None) => TargetSpec::Power(from),
            ("ramp", Some(to_kind), Some(to_value)) => TargetSpec::Ramp {
                from,
                to: parse_plan_target("ride_plan_blocks.to_value", &to_kind, to_value)?,
            },
            (other, _, _) => return Err(corrupt("ride_plan_blocks.target_kind", other)),
        };
        let cadence_rpm = self
            .cadence_rpm
            .map(|value| {
                let rpm = u8::try_from(value)
                    .map_err(|_| corrupt("ride_plan_blocks.cadence_rpm", value))?;
                if !(CADENCE_MIN_RPM..=CADENCE_MAX_RPM).contains(&rpm) {
                    return Err(corrupt("ride_plan_blocks.cadence_rpm", value));
                }
                Ok(rpm)
            })
            .transpose()?;
        Ok(Block {
            index: position,
            label: self.label,
            kind,
            duration_s,
            target,
            cadence_rpm,
        })
    }
}

fn parse_segment_kind(value: &str) -> Option<SegmentKind> {
    match value {
        "warmup" => Some(SegmentKind::Warmup),
        "work" => Some(SegmentKind::Work),
        "recovery" => Some(SegmentKind::Recovery),
        "steady" => Some(SegmentKind::Steady),
        "cooldown" => Some(SegmentKind::Cooldown),
        _ => None,
    }
}

fn parse_plan_target(column: &str, kind: &str, value: i64) -> Result<Target, PortError> {
    match kind {
        "absolute" => watt_from_i64(column, value).map(Target::Absolute),
        "percent_ftp" => {
            let percent = u16::try_from(value).map_err(|_| corrupt(column, value))?;
            if percent > 250 {
                return Err(corrupt(column, value));
            }
            Ok(Target::PercentFtp(percent))
        }
        other => Err(corrupt(column, format!("unknown target kind {other}"))),
    }
}

struct RawHeader {
    ride_id: String,
    schema_version: i64,
    started_at_ms: i64,
    base_ftp_w: i64,
    start_scale_n: i64,
    step_count: i64,
    effective_ftp_w: i64,
    zone_model: String,
    max_hr_bpm: Option<i64>,
    max_hr_source: Option<String>,
    start_mode: String,
    start_mode_source: String,
    free_ride: i64,
    plan_checksum: Option<String>,
}

impl RawHeader {
    fn into_header(self) -> Result<RideHeader, PortError> {
        if self.schema_version != i64::from(RIDE_RECORD_SCHEMA_VERSION) {
            return Err(PortError::Store(format!(
                "ride header schema version {} is unknown (supported {RIDE_RECORD_SCHEMA_VERSION})",
                self.schema_version
            )));
        }
        let ride_id =
            RideId::new(self.ride_id.clone()).map_err(|_| corrupt("ride_id", &self.ride_id))?;
        let started_at_epoch_ms = u64::try_from(self.started_at_ms)
            .map_err(|_| corrupt("started_at_ms", self.started_at_ms))?;
        let base_ftp_w = watt_from_i64("base_ftp_w", self.base_ftp_w)?;
        let start_scale_n = scale_from_i64("start_scale_n", self.start_scale_n)?;
        let step_count = scale_from_i64("step_count", self.step_count)?;
        let effective_ftp_w = watt_from_i64("effective_ftp_w", self.effective_ftp_w)?;
        if self.zone_model.trim().is_empty() {
            return Err(corrupt("zone_model", "empty"));
        }
        let max_hr_bpm = self
            .max_hr_bpm
            .map(|hr| flag_from_i64("max_hr_bpm", hr))
            .transpose()?;
        // `max_hr_source` is nullable: records written before migration 16
        // carry none. A source word without a value is corrupt, and a word
        // outside `measured` / `estimated` is a loud store error.
        let max_hr_source = match (max_hr_bpm, self.max_hr_source) {
            (None, None) => None,
            (Some(_), None) => None,
            (None, Some(word)) => {
                return Err(corrupt(
                    "max_hr_source",
                    format!("{word:?} without max_hr_bpm"),
                ));
            }
            (Some(_), Some(word)) => {
                Some(MaxHrSource::parse(&word).ok_or_else(|| corrupt("max_hr_source", &word))?)
            }
        };
        let start_mode = ControlMode::parse(&self.start_mode)
            .ok_or_else(|| corrupt("start_mode", &self.start_mode))?;
        let start_mode_source = StartModeSource::parse(&self.start_mode_source)
            .ok_or_else(|| corrupt("start_mode_source", &self.start_mode_source))?;
        let free_ride = match self.free_ride {
            0 => false,
            1 => true,
            other => return Err(corrupt("free_ride", other)),
        };
        let plan_checksum = self
            .plan_checksum
            .map(|text| {
                PlanChecksum::parse(&text)
                    .ok_or_else(|| corrupt("ride_headers.plan_checksum", &text))
            })
            .transpose()?;
        Ok(RideHeader {
            schema_version: RIDE_RECORD_SCHEMA_VERSION,
            ride_id,
            started_at_epoch_ms,
            base_ftp_w,
            start_scale_n,
            step_count,
            effective_ftp_w,
            zone_model: self.zone_model,
            max_hr_bpm,
            max_hr_source,
            start_mode,
            start_mode_source,
            free_ride,
            plan_checksum,
            devices: Vec::new(),
        })
    }
}

struct RawSample {
    seq: i64,
    at_ms: i64,
    device_id: String,
    metric: String,
    power_w: Option<i64>,
    cadence_rpm: Option<i64>,
    heart_rate_bpm: Option<i64>,
    speed_kmh: Option<i64>,
}

impl RawSample {
    fn into_sample(self) -> Result<Sample, PortError> {
        let seq = u64::try_from(self.seq)
            .ok()
            .filter(|seq| *seq >= 1)
            .ok_or_else(|| corrupt("ride_samples.seq", self.seq))?;
        if self.at_ms < 0 {
            return Err(corrupt("ride_samples.at_ms", self.at_ms));
        }
        if self.device_id.trim().is_empty() {
            return Err(corrupt("ride_samples.device_id", "empty"));
        }
        let metric = parse_metric(&self.metric)
            .ok_or_else(|| corrupt("ride_samples.metric", &self.metric))?;
        let power = self
            .power_w
            .map(|w| watt_from_i64("ride_samples.power_w", w))
            .transpose()?;
        let cadence_rpm = self
            .cadence_rpm
            .map(|v| u8_from_i64("ride_samples.cadence_rpm", v))
            .transpose()?;
        let heart_rate_bpm = self
            .heart_rate_bpm
            .map(|v| u8_from_i64("ride_samples.heart_rate_bpm", v))
            .transpose()?;
        let speed_kmh = self
            .speed_kmh
            .map(|v| u16_from_i64("ride_samples.speed_kmh", v))
            .transpose()?;
        Ok(Sample {
            seq,
            at: Millis::from_millis(self.at_ms),
            source: SourceId::new(DeviceId::new(self.device_id), metric),
            power,
            cadence_rpm,
            heart_rate_bpm,
            speed_kmh,
        })
    }
}

struct RawIntervention {
    at_ms: i64,
    block_index: i64,
    kind: String,
    lead_in_ms: Option<i64>,
    to_mode: Option<String>,
    step_count: Option<i64>,
    effective_ftp_w: Option<i64>,
    ended_by: Option<String>,
    source_metric: Option<String>,
    from_device_id: Option<String>,
    to_device_id: Option<String>,
}

impl RawIntervention {
    fn into_intervention(self) -> Result<RideIntervention, PortError> {
        if self.at_ms < 0 {
            return Err(corrupt("ride_interventions.at_ms", self.at_ms));
        }
        if self.block_index < 0 {
            return Err(corrupt("ride_interventions.block_index", self.block_index));
        }
        let block_index = u32::try_from(self.block_index)
            .map_err(|_| corrupt("ride_interventions.block_index", self.block_index))?;
        let source_fields_present = self.source_metric.is_some()
            || self.from_device_id.is_some()
            || self.to_device_id.is_some();
        let no_present = self.lead_in_ms.is_none()
            && self.to_mode.is_none()
            && self.step_count.is_none()
            && self.effective_ftp_w.is_none()
            && self.ended_by.is_none()
            && !source_fields_present;
        let kind = match self.kind.as_str() {
            "pause" => {
                if !no_present {
                    return Err(corrupt("ride_interventions", "pause carries a payload"));
                }
                InterventionKind::Pause
            }
            "resume" => {
                if self.to_mode.is_some()
                    || self.step_count.is_some()
                    || self.effective_ftp_w.is_some()
                    || self.ended_by.is_some()
                    || source_fields_present
                {
                    return Err(corrupt(
                        "ride_interventions",
                        "resume carries a foreign payload",
                    ));
                }
                let lead_in = self
                    .lead_in_ms
                    .ok_or_else(|| corrupt("ride_interventions.lead_in_ms", "missing"))?;
                let lead_in_ms = u64::try_from(lead_in)
                    .map_err(|_| corrupt("ride_interventions.lead_in_ms", lead_in))?;
                InterventionKind::Resume { lead_in_ms }
            }
            "next_block" => {
                if !no_present {
                    return Err(corrupt(
                        "ride_interventions",
                        "next_block carries a payload",
                    ));
                }
                InterventionKind::NextBlock
            }
            "mode_switch" => {
                if self.lead_in_ms.is_some()
                    || self.step_count.is_some()
                    || self.effective_ftp_w.is_some()
                    || self.ended_by.is_some()
                    || source_fields_present
                {
                    return Err(corrupt(
                        "ride_interventions",
                        "mode_switch carries a foreign payload",
                    ));
                }
                let mode = self
                    .to_mode
                    .as_deref()
                    .ok_or_else(|| corrupt("ride_interventions.to_mode", "missing"))?;
                let to = ControlMode::parse(mode)
                    .ok_or_else(|| corrupt("ride_interventions.to_mode", mode))?;
                InterventionKind::ModeSwitch { to }
            }
            "scale_step" => {
                if self.lead_in_ms.is_some()
                    || self.to_mode.is_some()
                    || self.ended_by.is_some()
                    || source_fields_present
                {
                    return Err(corrupt(
                        "ride_interventions",
                        "scale_step carries a foreign payload",
                    ));
                }
                let step_count = self
                    .step_count
                    .ok_or_else(|| corrupt("ride_interventions.step_count", "missing"))?;
                let step_count = scale_step_from_i64("ride_interventions.step_count", step_count)?;
                let effective_ftp_w = self
                    .effective_ftp_w
                    .ok_or_else(|| corrupt("ride_interventions.effective_ftp_w", "missing"))?;
                let effective_ftp_w =
                    watt_from_i64("ride_interventions.effective_ftp_w", effective_ftp_w)?;
                InterventionKind::ScaleStep {
                    step_count,
                    effective_ftp_w,
                }
            }
            "ended_by" => {
                if self.lead_in_ms.is_some()
                    || self.to_mode.is_some()
                    || self.step_count.is_some()
                    || self.effective_ftp_w.is_some()
                    || source_fields_present
                {
                    return Err(corrupt(
                        "ride_interventions",
                        "ended_by carries a foreign payload",
                    ));
                }
                let ended = self
                    .ended_by
                    .as_deref()
                    .ok_or_else(|| corrupt("ride_interventions.ended_by", "missing"))?;
                let ended_by = EndedBy::parse(ended)
                    .ok_or_else(|| corrupt("ride_interventions.ended_by", ended))?;
                InterventionKind::EndedBy(ended_by)
            }
            "source_switch" => {
                if self.lead_in_ms.is_some()
                    || self.to_mode.is_some()
                    || self.step_count.is_some()
                    || self.effective_ftp_w.is_some()
                    || self.ended_by.is_some()
                {
                    return Err(corrupt(
                        "ride_interventions",
                        "source_switch carries a foreign payload",
                    ));
                }
                let metric_word = self
                    .source_metric
                    .as_deref()
                    .ok_or_else(|| corrupt("ride_interventions.source_metric", "missing"))?;
                let metric = parse_metric(metric_word)
                    .ok_or_else(|| corrupt("ride_interventions.source_metric", metric_word))?;
                let from = parse_device_id("from_device_id", self.from_device_id)?;
                let to = parse_device_id("to_device_id", self.to_device_id)?;
                if from.is_none() && to.is_none() {
                    return Err(corrupt(
                        "ride_interventions",
                        "source_switch names neither an old nor a new source",
                    ));
                }
                InterventionKind::SourceSwitch { metric, from, to }
            }
            other => return Err(corrupt("ride_interventions.kind", other)),
        };
        Ok(RideIntervention {
            at: Millis::from_millis(self.at_ms),
            block_index,
            kind,
        })
    }
}

/// One `ride_gaps` row as read: decoded into a [`RideGap`] with loud errors on
/// anything the schema would not have written.
struct RawGap {
    source_device_id: String,
    source_metric: String,
    start_ms: i64,
    end_ms: i64,
    cause: String,
    expected_period_ms: i64,
}

impl RawGap {
    fn into_gap(self) -> Result<RideGap, PortError> {
        if self.source_device_id.trim().is_empty() {
            return Err(corrupt("ride_gaps.source_device_id", "empty"));
        }
        let metric = parse_metric(&self.source_metric)
            .ok_or_else(|| corrupt("ride_gaps.source_metric", &self.source_metric))?;
        let cause =
            GapCause::parse(&self.cause).ok_or_else(|| corrupt("ride_gaps.cause", &self.cause))?;
        let gap = RideGap::new(
            SourceId::new(DeviceId::new(self.source_device_id), metric),
            Millis::from_millis(self.start_ms),
            Millis::from_millis(self.end_ms),
            cause,
            self.expected_period_ms,
        );
        gap.validate().map_err(|reason| {
            PortError::Store(format!("corrupt ride record ride_gaps: {reason}"))
        })?;
        Ok(gap)
    }
}

fn validate_gap(gap: &RideGap) -> Result<(), PortError> {
    gap.validate()
        .map_err(|reason| PortError::Store(format!("invalid gap: {reason}")))
}

fn validate_header(header: &RideHeader) -> Result<(), PortError> {
    if header.schema_version != RIDE_RECORD_SCHEMA_VERSION {
        return Err(PortError::Store(format!(
            "ride header schema version {} is unknown (supported {RIDE_RECORD_SCHEMA_VERSION})",
            header.schema_version
        )));
    }
    if let Err(reason) = header.validate_snapshot() {
        return Err(PortError::Store(format!(
            "invalid ride header for {}: {reason}",
            header.ride_id
        )));
    }
    u64_to_i64(header.started_at_epoch_ms, "started_at_ms")?;
    Ok(())
}

fn validate_intervention(intervention: &RideIntervention) -> Result<(), PortError> {
    if intervention.at.as_millis() < 0 {
        return Err(PortError::Store(format!(
            "invalid intervention: ride-relative time {} ms is negative",
            intervention.at.as_millis()
        )));
    }
    match &intervention.kind {
        InterventionKind::Resume { lead_in_ms } => {
            u64_to_i64(*lead_in_ms, "lead_in_ms")?;
        }
        InterventionKind::ScaleStep { step_count, .. } => {
            if !(SCALE_STEP_MIN_D..=SCALE_STEP_MAX_D).contains(step_count) {
                return Err(PortError::Store(format!(
                    "invalid intervention: scale step_count {step_count} is outside \
                     {SCALE_STEP_MIN_D}..={SCALE_STEP_MAX_D}"
                )));
            }
        }
        InterventionKind::Pause
        | InterventionKind::NextBlock
        | InterventionKind::ModeSwitch { .. }
        | InterventionKind::EndedBy(_) => {}
        InterventionKind::SourceSwitch { from, to, .. } => {
            if from
                .as_ref()
                .is_some_and(|id| id.as_str().trim().is_empty())
                || to.as_ref().is_some_and(|id| id.as_str().trim().is_empty())
            {
                return Err(PortError::Store(
                    "invalid intervention: source switch carries an empty device id".to_string(),
                ));
            }
            if from.is_none() && to.is_none() {
                return Err(PortError::Store(
                    "invalid intervention: source switch names neither an old nor a new source"
                        .to_string(),
                ));
            }
        }
    }
    Ok(())
}

struct InterventionColumns<'a> {
    kind: &'static str,
    lead_in_ms: Option<i64>,
    to_mode: Option<&'static str>,
    step_count: Option<i64>,
    effective_ftp_w: Option<i64>,
    ended_by: Option<&'static str>,
    source_metric: Option<&'static str>,
    from_device_id: Option<&'a str>,
    to_device_id: Option<&'a str>,
}

fn intervention_columns(intervention: &RideIntervention) -> InterventionColumns<'_> {
    let empty = |kind| InterventionColumns {
        kind,
        lead_in_ms: None,
        to_mode: None,
        step_count: None,
        effective_ftp_w: None,
        ended_by: None,
        source_metric: None,
        from_device_id: None,
        to_device_id: None,
    };
    match &intervention.kind {
        InterventionKind::Pause => empty("pause"),
        InterventionKind::Resume { lead_in_ms } => InterventionColumns {
            lead_in_ms: Some(i64::try_from(*lead_in_ms).unwrap_or(i64::MAX)),
            ..empty("resume")
        },
        InterventionKind::NextBlock => empty("next_block"),
        InterventionKind::ModeSwitch { to } => InterventionColumns {
            to_mode: Some(to.as_str()),
            ..empty("mode_switch")
        },
        InterventionKind::ScaleStep {
            step_count,
            effective_ftp_w,
        } => InterventionColumns {
            step_count: Some(i64::from(*step_count)),
            effective_ftp_w: Some(i64::from(effective_ftp_w.value())),
            ..empty("scale_step")
        },
        InterventionKind::EndedBy(ended) => InterventionColumns {
            ended_by: Some(ended.as_str()),
            ..empty("ended_by")
        },
        InterventionKind::SourceSwitch { metric, from, to } => InterventionColumns {
            source_metric: Some(metric_word(*metric)),
            from_device_id: from.as_ref().map(DeviceId::as_str),
            to_device_id: to.as_ref().map(DeviceId::as_str),
            ..empty("source_switch")
        },
    }
}

/// Canonical hash over stored record *values* (ADR-0007 point 6), not over
/// database pages or file bytes: the same ride produces the same hash after a
/// reopen, a copy or a checkpoint.
fn record_hash(record: &RideRecord) -> String {
    let mut h = Hasher::new();
    let header = &record.header;
    h.u64("schema", u64::from(header.schema_version));
    h.str("ride_id", header.ride_id.as_str());
    h.u64("started_at", header.started_at_epoch_ms);
    h.u64("base_ftp", u64::from(header.base_ftp_w.value()));
    h.i64("start_scale", i64::from(header.start_scale_n));
    h.i64("steps", i64::from(header.step_count));
    h.u64("effective_ftp", u64::from(header.effective_ftp_w.value()));
    h.str("zone_model", &header.zone_model);
    h.opt_u8("max_hr", header.max_hr_bpm);
    match header.max_hr_source {
        Some(source) => h.str("max_hr_source", source.word()),
        None => h.str("max_hr_source", "-"),
    }
    h.str("start_mode", header.start_mode.as_str());
    h.str("start_mode_source", header.start_mode_source.as_str());
    h.u64("free_ride", if header.free_ride { 1 } else { 0 });
    match header.plan_checksum {
        Some(checksum) => h.str("plan_checksum", &checksum.to_string()),
        None => h.str("plan_checksum", "-"),
    }
    match &record.plan {
        None => h.str("plan", "-"),
        Some(plan) => {
            h.str("plan", "present");
            h.str("plan_workout_id", plan.workout_id.as_str());
            h.str("plan_name", &plan.workout_name);
            match plan.repeat_count {
                None => h.str("plan_repeat", "-"),
                Some(count) => {
                    h.str("plan_repeat", "some");
                    h.u64("plan_repeat_count", u64::from(count));
                }
            }
            h.u64("plan_total_duration", u64::from(plan.total_duration_s));
            h.u64("plan_block_count", plan.blocks.len() as u64);
            for block in &plan.blocks {
                h.u64("plan_block_index", u64::from(block.ordinal));
                h.str("plan_block_label", &block.label);
                h.str("plan_block_kind", block.kind.as_str());
                h.u64("plan_block_duration", u64::from(block.duration_s));
                match &block.target {
                    TargetSpec::Power(target) => {
                        h.str("plan_target", "power");
                        hash_target(&mut h, "plan_from", *target);
                    }
                    TargetSpec::Ramp { from, to } => {
                        h.str("plan_target", "ramp");
                        hash_target(&mut h, "plan_from", *from);
                        hash_target(&mut h, "plan_to", *to);
                    }
                }
                h.opt_u8("plan_cadence", block.cadence_rpm);
            }
        }
    }
    h.u64("device_count", header.devices.len() as u64);
    for device in &header.devices {
        h.str("device_id", device.device.as_str());
        h.str("device_name", &device.name);
        h.u64("role_count", device.roles.len() as u64);
        for role in &device.roles {
            h.str("role", role.as_str());
        }
    }
    h.u64("intervention_count", record.interventions.len() as u64);
    for intervention in &record.interventions {
        h.i64("at", intervention.at.as_millis());
        h.u64("block", u64::from(intervention.block_index));
        match &intervention.kind {
            InterventionKind::Pause => h.str("kind", "pause"),
            InterventionKind::Resume { lead_in_ms } => {
                h.str("kind", "resume");
                h.u64("lead_in", *lead_in_ms);
            }
            InterventionKind::NextBlock => h.str("kind", "next_block"),
            InterventionKind::ModeSwitch { to } => {
                h.str("kind", "mode_switch");
                h.str("to_mode", to.as_str());
            }
            InterventionKind::ScaleStep {
                step_count,
                effective_ftp_w,
            } => {
                h.str("kind", "scale_step");
                h.i64("steps", i64::from(*step_count));
                h.u64("effective_ftp", u64::from(effective_ftp_w.value()));
            }
            InterventionKind::EndedBy(ended) => {
                h.str("kind", "ended_by");
                h.str("ended", ended.as_str());
            }
            InterventionKind::SourceSwitch { metric, from, to } => {
                h.str("kind", "source_switch");
                h.str("source_metric", metric_word(*metric));
                match from {
                    Some(id) => h.str("from_device", id.as_str()),
                    None => h.str("from_device", "-"),
                }
                match to {
                    Some(id) => h.str("to_device", id.as_str()),
                    None => h.str("to_device", "-"),
                }
            }
        }
    }
    h.u64("sample_count", record.samples.len() as u64);
    for sample in &record.samples {
        h.u64("seq", sample.seq);
        h.i64("at", sample.at.as_millis());
        h.str("device", sample.source.device.as_str());
        h.str("metric", metric_word(sample.source.metric));
        h.opt_u16("power", sample.power.map(Watt::value));
        h.opt_u8("cadence", sample.cadence_rpm);
        h.opt_u8("heart_rate", sample.heart_rate_bpm);
        h.opt_u16("speed", sample.speed_kmh);
    }
    h.u64("gap_count", record.gaps.len() as u64);
    for gap in &record.gaps {
        h.str("gap_device", gap.source.device.as_str());
        h.str("gap_metric", metric_word(gap.source.metric));
        h.i64("gap_start", gap.start.as_millis());
        h.i64("gap_end", gap.end.as_millis());
        h.str("gap_cause", gap.cause.word());
        h.i64("gap_period", gap.expected_period_ms);
    }
    h.u64("connection_log_count", record.connection_log.len() as u64);
    for entry in &record.connection_log {
        h.i64("connection_at", entry.at.as_millis());
        h.str("connection_kind", entry.kind());
        h.str("connection_fields", &entry.fields_line());
    }
    format!("fnv1a64:{:016x}", h.finish())
}

struct Hasher {
    hash: u64,
}

fn hash_target(h: &mut Hasher, tag: &str, target: Target) {
    match target {
        Target::Absolute(watts) => {
            h.str(tag, "absolute");
            h.u64("value", u64::from(watts.value()));
        }
        Target::PercentFtp(percent) => {
            h.str(tag, "percent_ftp");
            h.u64("value", u64::from(percent));
        }
    }
}

impl Hasher {
    fn new() -> Self {
        Self {
            hash: 0xcbf2_9ce4_8422_2325,
        }
    }

    fn bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.hash ^= u64::from(*byte);
            self.hash = self.hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    fn str(&mut self, tag: &str, value: &str) {
        self.bytes(tag.as_bytes());
        self.bytes(b"=");
        self.u64("len", value.len() as u64);
        self.bytes(value.as_bytes());
    }

    fn u64(&mut self, tag: &str, value: u64) {
        self.bytes(tag.as_bytes());
        self.bytes(b"=");
        self.bytes(&value.to_be_bytes());
    }

    fn i64(&mut self, tag: &str, value: i64) {
        self.bytes(tag.as_bytes());
        self.bytes(b"=");
        self.bytes(&value.to_be_bytes());
    }

    fn opt_u8(&mut self, tag: &str, value: Option<u8>) {
        match value {
            None => {
                self.bytes(tag.as_bytes());
                self.bytes(b"=-");
            }
            Some(value) => {
                self.bytes(tag.as_bytes());
                self.bytes(b"=");
                self.bytes(&[value]);
            }
        }
    }

    fn opt_u16(&mut self, tag: &str, value: Option<u16>) {
        match value {
            None => {
                self.bytes(tag.as_bytes());
                self.bytes(b"=-");
            }
            Some(value) => {
                self.bytes(tag.as_bytes());
                self.bytes(b"=");
                self.bytes(&value.to_be_bytes());
            }
        }
    }

    fn finish(&self) -> u64 {
        self.hash
    }
}

fn insert_plan(
    tx: &Transaction<'_>,
    ride: &RideId,
    plan: &RidePlanSnapshot,
) -> Result<(), PortError> {
    tx.execute(
        INSERT_PLAN,
        params![
            ride.as_str(),
            plan.workout_id.as_str(),
            plan.workout_name.as_str(),
            plan.repeat_count.map(i64::from),
            i64::from(plan.total_duration_s),
            plan.plan_checksum.to_string(),
        ],
    )
    .map_err(db_error)?;
    let mut stmt = tx.prepare(INSERT_PLAN_BLOCK).map_err(db_error)?;
    for block in &plan.blocks {
        let index = i64::from(block.ordinal);
        let (target_kind, from_kind, from_value, to_kind, to_value) =
            encode_block_target(&block.target);
        stmt.execute(params![
            ride.as_str(),
            index,
            block.label.as_str(),
            block.kind.as_str(),
            i64::from(block.duration_s),
            target_kind,
            from_kind,
            from_value,
            to_kind,
            to_value,
            block.cadence_rpm.map(i64::from),
        ])
        .map_err(db_error)?;
    }
    Ok(())
}

fn encode_target_parts(target: Target) -> (&'static str, i64) {
    match target {
        Target::Absolute(watts) => ("absolute", i64::from(watts.value())),
        Target::PercentFtp(percent) => ("percent_ftp", i64::from(percent)),
    }
}

fn encode_block_target(
    target: &TargetSpec,
) -> (
    &'static str,
    &'static str,
    i64,
    Option<&'static str>,
    Option<i64>,
) {
    match target {
        TargetSpec::Power(power) => {
            let (kind, value) = encode_target_parts(*power);
            ("power", kind, value, None, None)
        }
        TargetSpec::Ramp { from, to } => {
            let (from_kind, from_value) = encode_target_parts(*from);
            let (to_kind, to_value) = encode_target_parts(*to);
            ("ramp", from_kind, from_value, Some(to_kind), Some(to_value))
        }
    }
}

fn validate_plan(header: &RideHeader, plan: &RidePlanSnapshot) -> Result<(), PortError> {
    if header.free_ride {
        return Err(PortError::Store(
            "invalid ride plan: a free ride carries no plan".to_string(),
        ));
    }
    let Some(expected) = header.plan_checksum else {
        return Err(PortError::Store(
            "invalid ride plan: a planned ride header must carry the plan checksum".to_string(),
        ));
    };
    if plan.plan_checksum != expected {
        return Err(PortError::Store(format!(
            "invalid ride plan: plan checksum {} does not match header plan_checksum {expected}",
            plan.plan_checksum
        )));
    }
    plan.validate()
        .map_err(|error| PortError::Store(format!("invalid ride plan: {error}")))
}

fn not_opened(ride: &RideId) -> PortError {
    PortError::Store(format!("ride {ride} is not opened"))
}

fn insert_header(tx: &Transaction<'_>, header: &RideHeader) -> Result<(), PortError> {
    tx.execute(
        INSERT_HEADER,
        params![
            header.ride_id.as_str(),
            i64::from(header.schema_version),
            u64_to_i64(header.started_at_epoch_ms, "started_at_ms")?,
            i64::from(header.base_ftp_w.value()),
            i64::from(header.start_scale_n),
            i64::from(header.step_count),
            i64::from(header.effective_ftp_w.value()),
            header.zone_model.as_str(),
            header.max_hr_bpm.map(i64::from),
            header.max_hr_source.map(MaxHrSource::word),
            header.start_mode.as_str(),
            header.start_mode_source.as_str(),
            if header.free_ride { 1 } else { 0 },
            header.plan_checksum.map(|checksum| checksum.to_string()),
        ],
    )
    .map_err(db_error)?;
    for (ordinal, device) in header.devices.iter().enumerate() {
        let ordinal = i64::try_from(ordinal)
            .map_err(|_| PortError::Store("too many devices in a ride header".to_string()))?;
        tx.execute(
            INSERT_DEVICE,
            params![
                header.ride_id.as_str(),
                ordinal,
                device.device.as_str(),
                device.name.as_str(),
            ],
        )
        .map_err(db_error)?;
        for (role_ordinal, role) in device.roles.iter().enumerate() {
            let role_ordinal = i64::try_from(role_ordinal)
                .map_err(|_| PortError::Store("too many roles for a ride device".to_string()))?;
            tx.execute(
                INSERT_ROLE,
                params![
                    header.ride_id.as_str(),
                    device.device.as_str(),
                    role_ordinal,
                    role.as_str(),
                ],
            )
            .map_err(db_error)?;
        }
    }
    Ok(())
}

fn insert_samples(tx: &Transaction<'_>, ride: &RideId, batch: &[Sample]) -> Result<(), PortError> {
    let mut stmt = tx.prepare(INSERT_SAMPLE).map_err(db_error)?;
    for sample in batch {
        if sample.seq == 0 {
            return Err(PortError::Store("sample seq must start at 1".to_string()));
        }
        let seq = u64_to_i64(sample.seq, "sample seq")?;
        let at_ms = sample.at.as_millis();
        if at_ms < 0 {
            return Err(PortError::Store(format!(
                "sample {} has negative ride time {at_ms} ms",
                sample.seq
            )));
        }
        if sample.source.device.as_str().is_empty() {
            return Err(PortError::Store(format!(
                "sample {} has an empty device id",
                sample.seq
            )));
        }
        stmt.execute(params![
            ride.as_str(),
            seq,
            at_ms,
            sample.source.device.as_str(),
            metric_word(sample.source.metric),
            sample.power.map(|w| i64::from(w.value())),
            sample.cadence_rpm.map(i64::from),
            sample.heart_rate_bpm.map(i64::from),
            sample.speed_kmh.map(i64::from),
        ])
        .map_err(db_error)?;
    }
    Ok(())
}

impl RideLogPort for SqliteStore {
    fn open_ride(&mut self, header: &RideHeader) -> Result<(), PortError> {
        validate_header(header)?;
        let tx = self.conn_mut().transaction().map_err(db_error)?;
        insert_header(&tx, header)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn open_planned_ride(
        &mut self,
        header: &RideHeader,
        plan: &RidePlanSnapshot,
    ) -> Result<(), PortError> {
        validate_header(header)?;
        validate_plan(header, plan)?;
        let tx = self.conn_mut().transaction().map_err(db_error)?;
        insert_header(&tx, header)?;
        insert_plan(&tx, &header.ride_id, plan)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn append(&mut self, ride: &RideId, batch: &[Sample]) -> Result<Committed, PortError> {
        let last = self.last_committed(ride)?.ok_or_else(|| not_opened(ride))?;
        for (index, sample) in batch.iter().enumerate() {
            let expected = last.saturating_add(1).saturating_add(index as u64);
            if sample.seq != expected {
                return Err(PortError::Store(format!(
                    "sample sequence {} does not follow {}, expected {expected}",
                    sample.seq,
                    expected - 1
                )));
            }
        }
        if batch.is_empty() {
            return Ok(Committed::new(ride.clone(), last));
        }
        let tx = self.conn_mut().transaction().map_err(db_error)?;
        insert_samples(&tx, ride, batch)?;
        tx.commit().map_err(db_error)?;
        Ok(Committed::new(
            ride.clone(),
            batch.last().map_or(last, |s| s.seq),
        ))
    }

    fn append_intervention(
        &mut self,
        ride: &RideId,
        intervention: &RideIntervention,
    ) -> Result<(), PortError> {
        if self
            .conn()
            .query_row(
                "SELECT 1 FROM ride_headers WHERE ride_id = ?1",
                [ride.as_str()],
                |row| row.get::<_, i64>(0),
            )
            .optional()
            .map_err(db_error)?
            .is_none()
        {
            return Err(not_opened(ride));
        }
        validate_intervention(intervention)?;
        let columns = intervention_columns(intervention);
        let tx = self.conn_mut().transaction().map_err(db_error)?;
        tx.execute(
            INSERT_INTERVENTION,
            params![
                ride.as_str(),
                intervention.at.as_millis(),
                i64::from(intervention.block_index),
                columns.kind,
                columns.lead_in_ms,
                columns.to_mode,
                columns.step_count,
                columns.effective_ftp_w,
                columns.ended_by,
                columns.source_metric,
                columns.from_device_id,
                columns.to_device_id,
            ],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn append_gap(&mut self, ride: &RideId, gap: &RideGap) -> Result<(), PortError> {
        if !self.ride_is_opened(ride)? {
            return Err(not_opened(ride));
        }
        validate_gap(gap)?;
        let tx = self.conn_mut().transaction().map_err(db_error)?;
        tx.execute(
            INSERT_GAP,
            params![
                ride.as_str(),
                gap.source.device.as_str(),
                metric_word(gap.source.metric),
                gap.start.as_millis(),
                gap.end.as_millis(),
                gap.cause.word(),
                gap.expected_period_ms,
            ],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn append_connection_entry(
        &mut self,
        ride: &RideId,
        entry: &ConnectionLogEntry,
    ) -> Result<(), PortError> {
        if !self.ride_is_opened(ride)? {
            return Err(not_opened(ride));
        }
        let at_ms = entry.at.as_millis();
        if at_ms < 0 {
            return Err(PortError::Store(format!(
                "invalid connection log entry: at_ms {at_ms} is negative"
            )));
        }
        let tx = self.conn_mut().transaction().map_err(db_error)?;
        tx.execute(
            INSERT_CONNECTION_ENTRY,
            params![ride.as_str(), at_ms, entry.kind(), entry.fields_line(),],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn unfinished_ride(&self) -> Result<Option<RideId>, PortError> {
        let found: Option<String> = self
            .conn()
            .query_row(SELECT_UNFINISHED_RIDE, [], |row| row.get(0))
            .optional()
            .map_err(db_error)?;
        found
            .map(|id| {
                RideId::new(id).map_err(|e| PortError::Store(format!("corrupt ride id: {e}")))
            })
            .transpose()
    }

    fn last_committed(&self, ride: &RideId) -> Result<Option<u64>, PortError> {
        let opened = self
            .conn()
            .query_row(
                "SELECT 1 FROM ride_headers WHERE ride_id = ?1",
                [ride.as_str()],
                |row| row.get::<_, i64>(0),
            )
            .optional()
            .map_err(db_error)?;
        if opened.is_none() {
            return Ok(None);
        }
        let max_seq: Option<i64> = self
            .conn()
            .query_row(
                "SELECT MAX(seq) FROM ride_samples WHERE ride_id = ?1",
                [ride.as_str()],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        match max_seq {
            None => Ok(Some(0)),
            Some(value) => u64::try_from(value)
                .map(Some)
                .map_err(|_| corrupt("ride_samples.seq", value)),
        }
    }

    fn read(&self, ride: &RideId) -> Result<Vec<Sample>, PortError> {
        let mut stmt = self.conn().prepare(SELECT_SAMPLE).map_err(db_error)?;
        let rows = stmt
            .query_map([ride.as_str()], |row| {
                Ok(RawSample {
                    seq: row.get(0)?,
                    at_ms: row.get(1)?,
                    device_id: row.get(2)?,
                    metric: row.get(3)?,
                    power_w: row.get(4)?,
                    cadence_rpm: row.get(5)?,
                    heart_rate_bpm: row.get(6)?,
                    speed_kmh: row.get(7)?,
                })
            })
            .map_err(db_error)?;
        let mut samples = Vec::new();
        for row in rows {
            samples.push(row.map_err(db_error)?.into_sample()?);
        }
        Ok(samples)
    }

    fn read_record(&self, ride: &RideId) -> Result<Option<RideRecord>, PortError> {
        self.read_record_variant(ride, true)
    }

    fn finalisation(&self, ride: &RideId) -> Result<Option<Finalised>, PortError> {
        // The finalisation index row is the one source that tells a finalised
        // ride from an unfinished or unknown one (BE-35): no intervention scan.
        read_finalisation(self.conn(), ride)
    }

    fn finalise(&mut self, ride: &RideId) -> Result<Finalised, PortError> {
        // A repeat finalise answers the stored row (BE-32, DATA-02): the first
        // call wrote the finalisation index row and the ride record is
        // immutable after it, so a second call neither recomputes the row nor
        // inserts a second one.
        if let Some(stored) = read_finalisation(self.conn(), ride)? {
            return Ok(stored);
        }
        let record = self
            .read_record(ride)?
            .ok_or_else(|| PortError::Store(format!("ride {ride} is not stored")))?;
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
            .unwrap_or(0);
        let row = finalisation_row(&record, now_ms);
        let zone_times = hr_zone_time_rows(&record)?;
        let tx = self.conn().unchecked_transaction().map_err(db_error)?;
        insert_finalisation(&tx, &row)?;
        insert_hr_zone_times(&tx, ride, &zone_times)?;
        let stored = read_finalisation(&tx, ride)?.ok_or_else(|| {
            PortError::Store(format!(
                "ride {ride} has no finalisation row after the insert"
            ))
        })?;
        tx.commit().map_err(db_error)?;
        Ok(stored)
    }

    fn hr_zone_times(&self, ride: &RideId) -> Result<Vec<HrZoneTime>, PortError> {
        let mut stmt = self
            .conn()
            .prepare(SELECT_HR_ZONE_TIMES)
            .map_err(db_error)?;
        let rows = stmt
            .query_map([ride.as_str()], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(db_error)?;
        let mut times = Vec::new();
        for row in rows {
            let (index, duration_ms) = row.map_err(db_error)?;
            let index = u8::try_from(index)
                .ok()
                .filter(|index| (1..=5).contains(index))
                .ok_or_else(|| corrupt("ride_hr_zone_times.zone_index", index))?;
            if duration_ms < 0 {
                return Err(corrupt("ride_hr_zone_times.duration_ms", duration_ms));
            }
            if times.iter().any(|time: &HrZoneTime| time.index == index) {
                return Err(corrupt("ride_hr_zone_times.zone_index", index));
            }
            times.push(HrZoneTime { index, duration_ms });
        }
        Ok(times)
    }
}

/// Build the finalisation index row from the stored record (BE-32): the
/// summary's `duration_ms`, `work_kj` and `avg_power_w` come from the same
/// [`summarize_ride`] the summary uses, the content hash from the stored record
/// values (ADR-0007 point 6) and `finalised_at_ms` is the wall-clock time the
/// row is written.
fn finalisation_row(record: &RideRecord, finalised_at_ms: u64) -> Finalised {
    let summary = summarize_ride(record, None, true);
    let duration_ms = u64::try_from(summary.duration_ms.max(0)).unwrap_or(0);
    Finalised {
        ride: record.header.ride_id.clone(),
        last_seq: record.samples.last().map_or(0, |sample| sample.seq),
        content_hash: record_hash(record),
        ended_at_ms: summary.ended_at_epoch_ms,
        duration_ms,
        work_kj: summary.work_kj,
        avg_power_w: summary.avg_power_w,
        finalised_at_ms,
    }
}

fn insert_finalisation(tx: &Transaction<'_>, row: &Finalised) -> Result<(), PortError> {
    tx.execute(
        INSERT_FINALISATION,
        params![
            row.ride.as_str(),
            u64_to_i64(row.ended_at_ms, "ride_finalisations.ended_at_ms")?,
            u64_to_i64(row.duration_ms, "ride_finalisations.duration_ms")?,
            row.work_kj.map(i64::from),
            row.avg_power_w.map(|watts| i64::from(watts.value())),
            u64_to_i64(row.last_seq, "ride_finalisations.finalised_seq")?,
            row.content_hash.as_str(),
            u64_to_i64(row.finalised_at_ms, "ride_finalisations.finalised_at_ms")?,
        ],
    )
    .map_err(db_error)?;
    Ok(())
}

/// The HR-zone rows a ride's first finalise stores (Q35 = b, BE-39): the five
/// band times of BE-30's `hr_zone_times` over the ride's **resolved**
/// heart-rate series (the export model's resolved series, BE-31) against the
/// ride's own stored max HR. A ride without a max HR has no rows; a ride with
/// a max HR but no resolved heart-rate sample has the five zero-duration rows.
fn hr_zone_time_rows(record: &RideRecord) -> Result<Vec<HrZoneTime>, PortError> {
    let Some(max_hr_bpm) = record.header.max_hr_bpm else {
        return Ok(Vec::new());
    };
    let model = ride_export(record);
    let samples: Vec<HrSample> = model
        .series(Metric::HeartRate)
        .iter()
        .map(|point| {
            let bpm = u8::try_from(point.value)
                .map_err(|_| corrupt("export model heart-rate series", point.value))?;
            Ok(HrSample {
                at: Millis::from_millis(point.t_ms),
                bpm,
            })
        })
        .collect::<Result<Vec<_>, PortError>>()?;
    Ok(ride_hr_zone_times(&samples, Some(u16::from(max_hr_bpm))))
}

fn insert_hr_zone_times(
    tx: &Transaction<'_>,
    ride: &RideId,
    times: &[HrZoneTime],
) -> Result<(), PortError> {
    let mut stmt = tx.prepare(INSERT_HR_ZONE_TIME).map_err(db_error)?;
    for time in times {
        stmt.execute(params![
            ride.as_str(),
            i64::from(time.index),
            time.duration_ms
        ])
        .map_err(db_error)?;
    }
    Ok(())
}

fn read_finalisation(conn: &Connection, ride: &RideId) -> Result<Option<Finalised>, PortError> {
    let raw = conn
        .query_row(SELECT_FINALISATION, [ride.as_str()], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, Option<i64>>(2)?,
                row.get::<_, Option<i64>>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, i64>(6)?,
            ))
        })
        .optional()
        .map_err(db_error)?;
    let Some((ended, duration, work, avg_power, seq, content_hash, at)) = raw else {
        return Ok(None);
    };
    let ended_at_ms =
        u64::try_from(ended).map_err(|_| corrupt("ride_finalisations.ended_at_ms", ended))?;
    let duration_ms =
        u64::try_from(duration).map_err(|_| corrupt("ride_finalisations.duration_ms", duration))?;
    let work_kj = work
        .map(|value| u32::try_from(value).map_err(|_| corrupt("ride_finalisations.work_kj", value)))
        .transpose()?;
    let avg_power_w = avg_power
        .map(|value| {
            let watts = u16::try_from(value)
                .map_err(|_| corrupt("ride_finalisations.avg_power_w", value))?;
            Watt::new(watts).map_err(|error| corrupt("ride_finalisations.avg_power_w", error))
        })
        .transpose()?;
    let finalised_seq =
        u64::try_from(seq).map_err(|_| corrupt("ride_finalisations.finalised_seq", seq))?;
    let finalised_at_ms =
        u64::try_from(at).map_err(|_| corrupt("ride_finalisations.finalised_at_ms", at))?;
    Ok(Some(Finalised {
        ride: ride.clone(),
        last_seq: finalised_seq,
        content_hash,
        ended_at_ms,
        duration_ms,
        work_kj,
        avg_power_w,
        finalised_at_ms,
    }))
}

impl SqliteStore {
    /// The record reader with the migration-15 variant: `with_max_hr_source`
    /// false reads the header before migration 16 has added the column.
    fn read_record_variant(
        &self,
        ride: &RideId,
        with_max_hr_source: bool,
    ) -> Result<Option<RideRecord>, PortError> {
        let Some(header) = self.read_header_variant(ride, with_max_hr_source)? else {
            return Ok(None);
        };
        let interventions = self.read_interventions(ride)?;
        let samples = self.read(ride)?;
        let gaps = self.read_gaps(ride)?;
        let connection_log = self.read_connection_log(ride)?;
        let plan = self.read_plan(ride, &header)?;
        Ok(Some(RideRecord {
            header,
            interventions,
            samples,
            gaps,
            connection_log,
            plan,
        }))
    }

    /// The migration-15 backfill (BE-32): one finalisation index row for every
    /// stored ride that carries an `ended_by` intervention, computed from the
    /// stored record with `plan` absent from the caller and the ride's own end
    /// as its finalisation time. Unfinished rides get no row and stay offered
    /// as unfinished. Runs inside the migration transaction.
    pub(crate) fn backfill_finalisations(&self, tx: &Transaction<'_>) -> Result<(), PortError> {
        let ids: Vec<String> = {
            let mut stmt = tx.prepare(SELECT_ENDED_RIDES).map_err(db_error)?;
            let rows = stmt
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(db_error)?;
            let mut ids = Vec::new();
            for row in rows {
                ids.push(row.map_err(db_error)?);
            }
            ids
        };
        for raw in ids {
            let ride =
                RideId::new(raw.clone()).map_err(|error| corrupt("ride_headers.ride_id", error))?;
            let record = self
                .read_record_variant(&ride, false)?
                .ok_or_else(|| corrupt("ride_headers.ride_id", &raw))?;
            let mut row = finalisation_row(&record, 0);
            row.finalised_at_ms = row.ended_at_ms;
            insert_finalisation(tx, &row)?;
        }
        Ok(())
    }

    /// The migration-16 backfill (BE-39, Q35 = b): for every ride already in
    /// the finalisation index whose header carries a max HR, writes the five
    /// `ride_hr_zone_times` rows computed exactly as `finalise` computes them
    /// (BE-30's band times over the stored record's resolved heart-rate
    /// series). A ride without a max HR gets no rows. Runs inside the
    /// migration transaction.
    pub(crate) fn backfill_hr_zone_times(&self, tx: &Transaction<'_>) -> Result<(), PortError> {
        let ids: Vec<String> = {
            let mut stmt = tx
                .prepare(SELECT_FINALISED_RIDES_WITH_MAX_HR)
                .map_err(db_error)?;
            let rows = stmt
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(db_error)?;
            let mut ids = Vec::new();
            for row in rows {
                ids.push(row.map_err(db_error)?);
            }
            ids
        };
        for raw in ids {
            let ride =
                RideId::new(raw.clone()).map_err(|error| corrupt("ride_headers.ride_id", error))?;
            let record = self
                .read_record(&ride)?
                .ok_or_else(|| corrupt("ride_headers.ride_id", &raw))?;
            let rows = hr_zone_time_rows(&record)?;
            insert_hr_zone_times(tx, &ride, &rows)?;
        }
        Ok(())
    }
}
