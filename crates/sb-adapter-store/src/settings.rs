//! The SQLite settings adapter (BE-01, PLT-17, WKT-16, WKT-17, WKT-19, WKT-21,
//! ANA-12, BE-39, BE-42).
//!
//! Reads and writes the single row of the typed `settings` table created by
//! migration 1 and extended by migration 16 (the max HR pair), migration 18
//! (the retention policy) and migration 19 (the athlete name); migration 29
//! adds the one-row `setup_state` table behind the first-run flag (BE-79,
//! PLT-21). A write is one SQLite transaction and returns only
//! after commit (NFR-32, NFR-33); reading a value the domain cannot accept —
//! an out-of-range FTP, an unknown mode word, a flag that is not 0/1, a corrupt
//! max-HR source word, a half-set max-HR pair or an unknown retention policy
//! word — is a loud [`PortError::Store`], never a silent default (PLT-09).

use rusqlite::{OptionalExtension, params};
use sb_domain::{
    DeviceId, MaxHr, MaxHrSource, Metric, SCALE_MAX_N, SCALE_MIN_N, SourcePriority, Watt,
    normalize_athlete_name,
};
use sb_ports::{
    AthleteSettings, AudioCategories, ControlMode, PortError, RetentionPolicy, SettingsPatch,
    SettingsPort,
};

use crate::db::{SqliteStore, db_error};

const SELECT_SETTINGS: &str = "SELECT ftp_w, ftp_is_default, start_scale_n, control_mode, \
     audio_countdown, audio_workout_end, audio_notice, max_hr_bpm, max_hr_source, \
     retention_policy, athlete_name FROM settings WHERE id = 1";

const UPDATE_SETTINGS: &str = "UPDATE settings SET \
     ftp_w = COALESCE(?1, ftp_w), \
     ftp_is_default = CASE WHEN ?1 IS NULL THEN ftp_is_default ELSE 0 END, \
     start_scale_n = COALESCE(?2, start_scale_n), \
     control_mode = COALESCE(?3, control_mode), \
     audio_countdown = COALESCE(?4, audio_countdown), \
     audio_workout_end = COALESCE(?5, audio_workout_end), \
     audio_notice = COALESCE(?6, audio_notice), \
     max_hr_bpm = COALESCE(?7, max_hr_bpm), \
     max_hr_source = COALESCE(?8, max_hr_source), \
     retention_policy = COALESCE(?9, retention_policy), \
     athlete_name = COALESCE(?10, athlete_name) \
     WHERE id = 1";

/// The raw row as SQLite returns it, before domain validation.
struct RawSettings {
    ftp_w: i64,
    ftp_is_default: i64,
    start_scale_n: i64,
    control_mode: String,
    audio_countdown: i64,
    audio_workout_end: i64,
    audio_notice: i64,
    max_hr_bpm: Option<i64>,
    max_hr_source: Option<String>,
    retention_policy: String,
    athlete_name: String,
}

impl RawSettings {
    fn into_settings(self) -> Result<AthleteSettings, PortError> {
        let ftp_w = u16::try_from(self.ftp_w)
            .ok()
            .and_then(|w| Watt::new(w).ok())
            .ok_or_else(|| corrupt("ftp_w", self.ftp_w.to_string()))?;
        let ftp_is_default = flag("ftp_is_default", self.ftp_is_default)?;
        let start_scale_n = i16::try_from(self.start_scale_n)
            .ok()
            .filter(|n| (SCALE_MIN_N..=SCALE_MAX_N).contains(n))
            .ok_or_else(|| corrupt("start_scale_n", self.start_scale_n.to_string()))?;
        let control_mode = ControlMode::parse(&self.control_mode).ok_or_else(|| {
            corrupt(
                "control_mode",
                format!("{:?} (expected \"erg\" or \"sim\")", self.control_mode),
            )
        })?;
        let audio_categories = AudioCategories {
            countdown: flag("audio_countdown", self.audio_countdown)?,
            workout_end: flag("audio_workout_end", self.audio_workout_end)?,
            notice: flag("audio_notice", self.audio_notice)?,
        };
        let max_hr = match (self.max_hr_bpm, self.max_hr_source) {
            (None, None) => None,
            (Some(bpm), Some(word)) => {
                let bpm = u16::try_from(bpm).map_err(|_| corrupt("max_hr_bpm", bpm.to_string()))?;
                let source = MaxHrSource::parse(&word).ok_or_else(|| {
                    corrupt(
                        "max_hr_source",
                        format!("{word:?} (expected \"measured\" or \"estimated\")"),
                    )
                })?;
                let value =
                    MaxHr::new(bpm, source).map_err(|_| corrupt("max_hr_bpm", bpm.to_string()))?;
                Some(value)
            }
            (bpm, source) => {
                return Err(corrupt(
                    "max_hr",
                    format!("max_hr_bpm = {bpm:?} and max_hr_source = {source:?} are not a pair"),
                ));
            }
        };
        let retention_policy = RetentionPolicy::parse(&self.retention_policy).ok_or_else(|| {
            corrupt(
                "retention_policy",
                format!(
                    "{:?} (expected \"keepForever\", \"months12\" or \"months6\")",
                    self.retention_policy
                ),
            )
        })?;
        // A stored name is always the normalised form: leading/trailing
        // whitespace, a control character or more than the maximum length is
        // a corrupt row, never silently trimmed on read (PLT-09).
        let athlete_name = normalize_athlete_name(&self.athlete_name)
            .ok()
            .filter(|name| name == &self.athlete_name)
            .ok_or_else(|| corrupt("athlete_name", self.athlete_name.clone()))?;
        Ok(AthleteSettings {
            ftp_w,
            ftp_is_default,
            start_scale_n,
            control_mode,
            audio_categories,
            max_hr,
            retention_policy,
            athlete_name,
        })
    }
}

impl SettingsPort for SqliteStore {
    fn load(&self) -> Result<AthleteSettings, PortError> {
        let raw = self
            .conn()
            .query_row(SELECT_SETTINGS, [], |row| {
                Ok(RawSettings {
                    ftp_w: row.get(0)?,
                    ftp_is_default: row.get(1)?,
                    start_scale_n: row.get(2)?,
                    control_mode: row.get(3)?,
                    audio_countdown: row.get(4)?,
                    audio_workout_end: row.get(5)?,
                    audio_notice: row.get(6)?,
                    max_hr_bpm: row.get(7)?,
                    max_hr_source: row.get(8)?,
                    retention_policy: row.get(9)?,
                    athlete_name: row.get(10)?,
                })
            })
            .optional()
            .map_err(db_error)?;
        let raw = raw.ok_or_else(|| PortError::Store("settings row is missing".to_string()))?;
        raw.into_settings()
    }

    fn save(&mut self, patch: &SettingsPatch) -> Result<AthleteSettings, PortError> {
        // The domain's patch rule owns the clamp and the name rejection: the
        // port takes a normalised patch only, so an out-of-range start scale
        // or an unnormalised athlete name is refused before the transaction and
        // changes nothing (the rejection rule lives in the domain, not here).
        match sb_domain::normalize_settings_patch(patch) {
            Ok(normalized) if normalized == *patch => {}
            Ok(_) => {
                return Err(PortError::Store(
                    "settings patch is not a normalised patch".to_string(),
                ));
            }
            Err(error) => return Err(PortError::Store(error.to_string())),
        }
        let audio = patch.audio_categories;
        let stamp = self.next_local_hlc()?;
        let tx = self.write_tx().map_err(db_error)?;
        let changed = tx
            .execute(
                UPDATE_SETTINGS,
                params![
                    patch.ftp_w.map(Watt::value),
                    patch.start_scale_n,
                    patch.control_mode.map(ControlMode::as_str),
                    audio.map(|a| a.countdown),
                    audio.map(|a| a.workout_end),
                    audio.map(|a| a.notice),
                    patch.max_hr.map(|hr| i64::from(hr.bpm())),
                    patch.max_hr.map(|hr| hr.source().word()),
                    patch.retention_policy.map(RetentionPolicy::word),
                    patch.athlete_name.as_deref(),
                ],
            )
            .map_err(db_error)?;
        if changed != 1 {
            return Err(PortError::Store("settings row is missing".to_string()));
        }
        // The columns this patch touched travel as replicated records
        // (replication plan §2 item 1, §4.3, §10.3): the ten replicated
        // settings columns plus `retention_policy` (Q60: every device prunes
        // the tombstones on the same policy), each its own LWW key.
        if let Some(hlc) = &stamp {
            let mut columns: Vec<&'static str> = Vec::new();
            if patch.ftp_w.is_some() {
                columns.push("ftp_w");
                columns.push("ftp_is_default");
            }
            if patch.start_scale_n.is_some() {
                columns.push("start_scale_n");
            }
            if patch.control_mode.is_some() {
                columns.push("control_mode");
            }
            if audio.is_some() {
                columns.push("audio_countdown");
                columns.push("audio_workout_end");
                columns.push("audio_notice");
            }
            if patch.max_hr.is_some() {
                columns.push("max_hr_bpm");
                columns.push("max_hr_source");
            }
            if patch.athlete_name.is_some() {
                columns.push("athlete_name");
            }
            if patch.retention_policy.is_some() {
                columns.push("retention_policy");
            }
            for column in columns {
                crate::cluster_replication::record_local_change_in(
                    &tx,
                    sb_ports::EntityKind::Setting,
                    column,
                    hlc,
                    sb_ports::ChangeOp::Upsert,
                )?;
            }
        }
        // Returns only after the transaction is committed (NFR-33).
        tx.commit().map_err(db_error)?;
        self.load()
    }

    fn load_source_priority(&self) -> Result<SourcePriority, PortError> {
        let mut stmt = self
            .conn()
            .prepare("SELECT metric, device_id, rank FROM source_priority ORDER BY metric, rank")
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
        let mut raw: Vec<(Metric, DeviceId, i64)> = Vec::new();
        for row in rows {
            let (metric_word, device_id, rank) = row.map_err(db_error)?;
            let metric = Metric::parse(&metric_word)
                .ok_or_else(|| corrupt("source_priority.metric", metric_word.clone()))?;
            if device_id.trim().is_empty() {
                return Err(corrupt("source_priority.device_id", "empty".to_string()));
            }
            if rank < 0 {
                return Err(corrupt("source_priority.rank", rank.to_string()));
            }
            raw.push((metric, DeviceId::new(device_id), rank));
        }
        let mut priority = SourcePriority::new();
        for metric in Metric::ALL {
            let mut entries: Vec<(i64, DeviceId)> = raw
                .iter()
                .filter(|(entry_metric, _, _)| *entry_metric == metric)
                .map(|(_, device, rank)| (*rank, device.clone()))
                .collect();
            entries.sort_by_key(|(rank, _)| *rank);
            for (expected, (rank, _)) in entries.iter().enumerate() {
                if *rank != expected as i64 {
                    return Err(corrupt(
                        "source_priority.rank",
                        format!("{rank} (expected {expected})"),
                    ));
                }
            }
            let order: Vec<DeviceId> = entries.into_iter().map(|(_, device)| device).collect();
            priority
                .set_order(metric, order)
                .map_err(|error| corrupt("source_priority", error.to_string()))?;
        }
        Ok(priority)
    }

    fn save_metric_priority(
        &mut self,
        metric: Metric,
        order: &[DeviceId],
    ) -> Result<SourcePriority, PortError> {
        // Validate the ordering before the transaction: a duplicate or empty
        // id must change nothing.
        let mut candidate = self.load_source_priority()?;
        candidate
            .set_order(metric, order.to_vec())
            .map_err(|error| PortError::Store(error.to_string()))?;
        let metric_word = metric_word(metric);
        // The whole table is one replicated LWW setting (plan §10.3): every
        // write stamps the `source_priority` key with the new table value.
        let stamp = self.next_local_hlc()?;
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute(
            "DELETE FROM source_priority WHERE metric = ?1",
            params![metric_word],
        )
        .map_err(db_error)?;
        for (rank, device) in order.iter().enumerate() {
            let rank = i64::try_from(rank)
                .map_err(|_| PortError::Store("source priority list is too long".to_string()))?;
            tx.execute(
                "INSERT INTO source_priority (metric, device_id, rank) VALUES (?1, ?2, ?3)",
                params![metric_word, device.as_str(), rank],
            )
            .map_err(db_error)?;
        }
        if let Some(hlc) = &stamp {
            crate::link_state::stamp_setting_key_in(&tx, "source_priority", hlc)?;
        }
        tx.commit().map_err(db_error)?;
        self.load_source_priority()
    }

    fn first_run_done(&self) -> Result<bool, PortError> {
        let raw: Option<i64> = self
            .conn()
            .query_row(
                "SELECT first_run_done FROM setup_state WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?;
        let raw = raw.ok_or_else(|| PortError::Store("setup_state row is missing".to_string()))?;
        flag("first_run_done", raw)
    }

    fn mark_first_run_done(&mut self) -> Result<bool, PortError> {
        let tx = self.write_tx().map_err(db_error)?;
        let changed = tx
            .execute("UPDATE setup_state SET first_run_done = 1 WHERE id = 1", [])
            .map_err(db_error)?;
        if changed != 1 {
            return Err(PortError::Store("setup_state row is missing".to_string()));
        }
        // Returns only after the transaction is committed (NFR-33).
        tx.commit().map_err(db_error)?;
        self.first_run_done()
    }
}

fn metric_word(metric: Metric) -> &'static str {
    match metric {
        Metric::Power => "power",
        Metric::Cadence => "cadence",
        Metric::HeartRate => "heart_rate",
        Metric::Speed => "speed",
    }
}

fn flag(column: &str, value: i64) -> Result<bool, PortError> {
    match value {
        0 => Ok(false),
        1 => Ok(true),
        other => Err(corrupt(column, format!("{other} (expected 0 or 1)"))),
    }
}

fn corrupt(column: &str, value: String) -> PortError {
    PortError::Store(format!("corrupt settings.{column}: {value}"))
}
