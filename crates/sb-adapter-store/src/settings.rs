//! The SQLite settings adapter (BE-01, PLT-17, WKT-16, WKT-17, WKT-19, WKT-21).
//!
//! Reads and writes the single row of the typed `settings` table created by
//! migration 1. A write is one SQLite transaction and returns only after
//! commit (NFR-32, NFR-33); reading a value the domain cannot accept — an
//! out-of-range FTP, an unknown mode word, a flag that is not 0/1 — is a loud
//! [`PortError::Store`], never a silent default (PLT-09).

use rusqlite::{OptionalExtension, params};
use sb_domain::{SCALE_MAX_N, SCALE_MIN_N, Watt};
use sb_ports::{
    AthleteSettings, AudioCategories, ControlMode, PortError, SettingsPatch, SettingsPort,
};

use crate::db::{SqliteStore, db_error};

const SELECT_SETTINGS: &str = "SELECT ftp_w, ftp_is_default, start_scale_n, control_mode, \
     audio_countdown, audio_workout_end, audio_notice FROM settings WHERE id = 1";

const UPDATE_SETTINGS: &str = "UPDATE settings SET \
     ftp_w = COALESCE(?1, ftp_w), \
     ftp_is_default = CASE WHEN ?1 IS NULL THEN ftp_is_default ELSE 0 END, \
     start_scale_n = COALESCE(?2, start_scale_n), \
     control_mode = COALESCE(?3, control_mode), \
     audio_countdown = COALESCE(?4, audio_countdown), \
     audio_workout_end = COALESCE(?5, audio_workout_end), \
     audio_notice = COALESCE(?6, audio_notice) \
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
        Ok(AthleteSettings {
            ftp_w,
            ftp_is_default,
            start_scale_n,
            control_mode,
            audio_categories,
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
                })
            })
            .optional()
            .map_err(db_error)?;
        let raw = raw.ok_or_else(|| PortError::Store("settings row is missing".to_string()))?;
        raw.into_settings()
    }

    fn save(&mut self, patch: &SettingsPatch) -> Result<AthleteSettings, PortError> {
        // Refuse an out-of-range start scale before the transaction: the type
        // alone cannot bound `n0`, and the refusal must change nothing.
        if let Some(n) = patch.start_scale_n {
            if !(SCALE_MIN_N..=SCALE_MAX_N).contains(&n) {
                return Err(PortError::Store(format!(
                    "start scale n0={n} is outside {SCALE_MIN_N}..={SCALE_MAX_N}"
                )));
            }
        }
        let audio = patch.audio_categories;
        let tx = self.conn_mut().transaction().map_err(db_error)?;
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
                ],
            )
            .map_err(db_error)?;
        if changed != 1 {
            return Err(PortError::Store("settings row is missing".to_string()));
        }
        // Returns only after the transaction is committed (NFR-33).
        tx.commit().map_err(db_error)?;
        self.load()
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
