//! Proves the real SQLite settings adapter (BE-01, Q20, ADR-0007) against a
//! real database file: defaults, restart survival, loud corrupt-data errors,
//! the idempotent migration runner, typed columns and the shared port contract.

use std::path::PathBuf;

use rusqlite::Connection;
use sb_adapter_store::{DATABASE_FILE_NAME, SqliteStore};
use sb_domain::{MaxHr, MaxHrSource, Watt};
use sb_ports::{
    AthleteSettings, AudioCategories, ControlMode, PortError, RetentionPolicy, SettingsPatch,
    SettingsPort,
};
use sb_testkit::settings_port_contract;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-settings-{tag}-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
        ));
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn db_path(dir: &TempDir) -> PathBuf {
    dir.0.join(DATABASE_FILE_NAME)
}

fn full_patch() -> SettingsPatch {
    SettingsPatch {
        ftp_w: Some(Watt::new(250).unwrap()),
        start_scale_n: Some(-12),
        control_mode: Some(ControlMode::Sim),
        audio_categories: Some(AudioCategories {
            countdown: false,
            workout_end: true,
            notice: false,
        }),
        max_hr: None,
        retention_policy: Some(RetentionPolicy::Months12),
        athlete_name: Some("Ada Lovelace".to_string()),
    }
}

#[test]
fn a_fresh_database_file_starts_with_the_documented_defaults() {
    let dir = TempDir::new("defaults");
    let store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    assert!(
        db_path(&dir).exists(),
        "the database is <data-dir>/statsbiker.db"
    );

    let settings = store.load().unwrap();
    assert_eq!(settings.ftp_w.value(), 200, "WKT-16 default FTP");
    assert!(settings.ftp_is_default, "WKT-16 default is flagged");
    assert_eq!(settings.start_scale_n, 0, "WKT-19 start scale 100 %");
    assert_eq!(settings.control_mode, ControlMode::Erg, "WKT-17 default");
    assert_eq!(
        settings.audio_categories,
        AudioCategories {
            countdown: true,
            workout_end: true,
            notice: true,
        },
        "WKT-21 all categories on"
    );
    assert_eq!(settings, AthleteSettings::default());
}

#[test]
fn a_write_is_committed_before_it_returns_and_survives_reopening() {
    let dir = TempDir::new("reopen");
    let path = db_path(&dir);

    let saved = {
        let mut store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
        let saved = store.save(&full_patch()).unwrap();
        assert_eq!(saved.ftp_w.value(), 250);
        assert!(
            !saved.ftp_is_default,
            "WKT-16 default clears on first write"
        );
        assert_eq!(saved.start_scale_n, -12);
        assert_eq!(saved.control_mode, ControlMode::Sim);
        assert_eq!(
            saved.audio_categories,
            AudioCategories {
                countdown: false,
                workout_end: true,
                notice: false,
            }
        );
        assert_eq!(
            saved.retention_policy,
            RetentionPolicy::Months12,
            "BE-42: the retention policy is written and committed with the rest"
        );
        assert_eq!(
            saved.athlete_name, "Ada Lovelace",
            "migration 19: the athlete name is written and committed with the rest"
        );

        // NFR-33: the write is durable when `save` returns — an independent
        // connection reads the committed row immediately, before any close.
        let reader = Connection::open(&path).unwrap();
        let ftp_w: i64 = reader
            .query_row("SELECT ftp_w FROM settings WHERE id = 1", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(ftp_w, 250, "the transaction is committed on return");
        saved
        // `store` (the writer) closes here; `reader` closes too.
    };

    // A new process would do exactly this: reopen the same database file.
    let reopened = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    assert_eq!(reopened.load().unwrap(), saved, "NFR-32: restart survival");
}

#[test]
fn the_migration_runner_is_idempotent_on_an_already_migrated_file() {
    let dir = TempDir::new("migrate");
    let path = db_path(&dir);

    {
        let mut store = SqliteStore::open(&path).unwrap();
        store
            .save(&SettingsPatch {
                ftp_w: Some(Watt::new(230).unwrap()),
                ..SettingsPatch::default()
            })
            .unwrap();
    }

    // Opening twice more sees user_version = 24 and applies no migration again.
    for _ in 0..2 {
        let store = SqliteStore::open(&path).unwrap();
        let settings = store.load().unwrap();
        assert_eq!(settings.ftp_w.value(), 230, "data survives re-open");
        assert!(!settings.ftp_is_default);
    }

    let raw = Connection::open(&path).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(
        version, 30,
        "migrations 1 to 30 are recorded in user_version"
    );
    let rows: i64 = raw
        .query_row("SELECT COUNT(*) FROM settings", [], |row| row.get(0))
        .unwrap();
    assert_eq!(rows, 1, "the default migration insert runs exactly once");
}

#[test]
fn a_database_from_a_newer_schema_version_is_a_loud_error() {
    let dir = TempDir::new("newer");
    let path = db_path(&dir);
    {
        // A database created by this build first, then written by a "future"
        // build that bumped user_version past the migrations we know.
        let _store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    }
    {
        let raw = Connection::open(&path).unwrap();
        raw.pragma_update(None, "user_version", 99).unwrap();
    }

    let err = match SqliteStore::open(&path) {
        Ok(_) => panic!("a newer user_version must not open silently"),
        Err(err) => err,
    };
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.is_permanent(), "PLT-09: no retry on a newer schema");
    let message = err.to_string();
    assert!(message.contains("99"), "names the found version: {message}");
    assert!(
        message.contains("newer"),
        "says the database is from the future: {message}"
    );
}

#[test]
fn a_corrupt_value_is_a_loud_read_error_not_a_default() {
    // Each case plants one value the domain cannot accept and expects the
    // adapter to fail the read with the column named, never to fall back to
    // the fresh-store default.
    let cases = [
        ("ftp_w = 9999", "ftp_w"),
        ("start_scale_n = 101", "start_scale_n"),
        ("control_mode = 'spin'", "control_mode"),
        ("ftp_is_default = 2", "ftp_is_default"),
        ("audio_countdown = 7", "audio_countdown"),
        ("audio_workout_end = -1", "audio_workout_end"),
        ("audio_notice = 5", "audio_notice"),
        ("athlete_name = ' Ada '", "athlete_name"),
    ];
    for (update, column) in cases {
        let dir = TempDir::new("corrupt");
        let path = db_path(&dir);
        {
            let _store = SqliteStore::open(&path).unwrap();
        }
        {
            // `ignore_check_constraints` lets the test plant what a damaged
            // file or a future bug could contain; STRICT still enforces the
            // column type (all planted values stay integers / TEXT).
            let raw = Connection::open(&path).unwrap();
            raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
                .unwrap();
            raw.execute_batch(&format!("UPDATE settings SET {update} WHERE id = 1;"))
                .unwrap_or_else(|e| panic!("plant {update}: {e}"));
        }

        let store = SqliteStore::open(&path).unwrap();
        let err = store
            .load()
            .expect_err(&format!("corrupt {update} must be a loud read error"));
        assert!(
            matches!(err, PortError::Store(_)),
            "{update}: expected a store error, got {err:?}"
        );
        assert!(
            err.is_permanent(),
            "{update}: corrupt reads are not retryable"
        );
        assert!(
            err.to_string().contains(column),
            "{update}: the error names the column: {err}"
        );
    }
}

#[test]
fn a_missing_settings_row_is_a_loud_error_not_a_default() {
    let dir = TempDir::new("missing-row");
    let path = db_path(&dir);
    {
        let _store = SqliteStore::open(&path).unwrap();
    }
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch("DELETE FROM settings WHERE id = 1;")
            .unwrap();
    }

    let store = SqliteStore::open(&path).unwrap();
    let err = store.load().expect_err("a missing row must not default");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.to_string().contains("missing"), "{err}");

    let mut store = store;
    let err = store
        .save(&SettingsPatch {
            ftp_w: Some(Watt::new(210).unwrap()),
            ..SettingsPatch::default()
        })
        .expect_err("a write without the settings row must fail");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
}

#[test]
fn the_settings_table_has_typed_columns_and_no_json_blob() {
    let dir = TempDir::new("table-info");
    let path = db_path(&dir);
    drop(SqliteStore::open(&path).unwrap());

    let raw = Connection::open(&path).unwrap();
    let mut stmt = raw.prepare("PRAGMA table_info(settings)").unwrap();
    let columns: Vec<(String, String)> = stmt
        .query_map([], |row| Ok((row.get(1)?, row.get(2)?)))
        .unwrap()
        .map(|row| row.unwrap())
        .collect();

    let expected = [
        ("id", "INTEGER"),
        ("ftp_w", "INTEGER"),
        ("ftp_is_default", "INTEGER"),
        ("start_scale_n", "INTEGER"),
        ("control_mode", "TEXT"),
        ("audio_countdown", "INTEGER"),
        ("audio_workout_end", "INTEGER"),
        ("audio_notice", "INTEGER"),
        ("max_hr_bpm", "INTEGER"),
        ("max_hr_source", "TEXT"),
        ("retention_policy", "TEXT"),
        ("athlete_name", "TEXT"),
    ];
    assert_eq!(
        columns,
        expected
            .iter()
            .map(|(name, kind)| (name.to_string(), kind.to_string()))
            .collect::<Vec<_>>(),
        "Q20: typed columns, one per setting"
    );
    for (name, kind) in &columns {
        assert_ne!(kind, "BLOB", "no blob column is allowed: {name}");
        assert!(
            !name.to_ascii_lowercase().contains("json"),
            "no JSON column is allowed: {name}"
        );
        assert!(
            kind == "INTEGER" || kind == "TEXT",
            "every column is a typed column, got {name} {kind}"
        );
    }

    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 30);
}

#[test]
fn the_sqlite_adapter_passes_the_settings_port_contract() {
    let dir = TempDir::new("contract");
    let mut next = 0u32;
    settings_port_contract(|| {
        next += 1;
        let path = dir.0.join(format!("settings-contract-{next}.db"));
        Box::new(SqliteStore::open(&path).expect("open fresh database")) as Box<dyn SettingsPort>
    });
}

/// BE-79 (PLT-21): the `first_run_done` setting of migration 29 — false on a
/// fresh store, marked true in a durable transaction that survives reopening,
/// and a missing or corrupt stored flag is a loud store error, never a
/// silent default (PLT-09).
#[test]
fn first_run_done_persists_over_reopen_and_a_missing_or_corrupt_flag_is_loud() {
    let dir = TempDir::new("first-run");
    {
        let mut store = SqliteStore::open(db_path(&dir)).unwrap();
        let raw = Connection::open(db_path(&dir)).unwrap();
        let (columns, row): (i64, i64) = raw
            .query_row(
                "SELECT (SELECT COUNT(*) FROM pragma_table_info('setup_state')), \
                        (SELECT COUNT(*) FROM setup_state WHERE id = 1)",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(
            (columns, row),
            (2, 1),
            "one typed one-row table from migration 29"
        );
        assert!(!store.first_run_done().expect("fresh flag reads"));
        assert!(
            store
                .mark_first_run_done()
                .expect("mark the first run done")
        );
    }
    {
        let mut store = SqliteStore::open(db_path(&dir)).unwrap();
        assert!(
            store.first_run_done().expect("flag after reopen"),
            "the mark is durable and survives a restart"
        );
        assert!(store.mark_first_run_done().expect("a second mark keeps it"));
    }
    // A corrupt stored flag value is a loud store error (written with the
    // CHECK guard off, as a damaged file would).
    {
        let raw = Connection::open(db_path(&dir)).unwrap();
        raw.execute_batch(
            "PRAGMA ignore_check_constraints = ON; \
             UPDATE setup_state SET first_run_done = 2 WHERE id = 1; \
             PRAGMA ignore_check_constraints = OFF;",
        )
        .unwrap();
    }
    {
        let store = SqliteStore::open(db_path(&dir)).unwrap();
        let err = store.first_run_done().expect_err("a corrupt flag is loud");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.to_string().contains("first_run_done"), "{err}");
    }
    // A missing row is a loud store error too, on read and on mark.
    {
        let raw = Connection::open(db_path(&dir)).unwrap();
        raw.execute("DELETE FROM setup_state WHERE id = 1", [])
            .unwrap();
    }
    {
        let mut store = SqliteStore::open(db_path(&dir)).unwrap();
        let err = store.first_run_done().expect_err("a missing row is loud");
        assert!(
            err.to_string().contains("setup_state row is missing"),
            "{err}"
        );
        let err = store
            .mark_first_run_done()
            .expect_err("marking without the row is loud");
        assert!(
            err.to_string().contains("setup_state row is missing"),
            "{err}"
        );
    }
}

#[test]
fn an_out_of_range_start_scale_is_refused_and_changes_nothing() {
    let dir = TempDir::new("refused");
    let mut store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    let before = store
        .save(&SettingsPatch {
            start_scale_n: Some(10),
            ..SettingsPatch::default()
        })
        .unwrap();
    let err = store
        .save(&SettingsPatch {
            start_scale_n: Some(-51),
            ..SettingsPatch::default()
        })
        .expect_err("n0 below 50 % must be refused");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert_eq!(
        store.load().unwrap(),
        before,
        "a refused write changes nothing"
    );
}

/// BE-16: the per-metric source priority survives reopening the database,
/// replaces one metric at a time and stays a typed table of the settings
/// store (migration 5).
#[test]
fn source_priority_survives_reopening_and_keeps_other_metrics() {
    use sb_domain::{DeviceId, Metric, SourcePriority};
    let dir = TempDir::new("priority-reopen");
    let kickr = DeviceId::new("ble:kickr");
    let assioma = DeviceId::new("ble:assioma");
    let strap = DeviceId::new("ble:strap");
    {
        let mut store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
        assert_eq!(
            store.load_source_priority().unwrap(),
            SourcePriority::new(),
            "a fresh store has no configured priority"
        );
        store
            .save_metric_priority(Metric::Power, &[assioma.clone(), kickr.clone()])
            .unwrap();
        store
            .save_metric_priority(Metric::HeartRate, std::slice::from_ref(&strap))
            .unwrap();
    }

    let mut reopened = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    let priority = reopened.load_source_priority().unwrap();
    assert_eq!(
        priority.order(Metric::Power),
        &[assioma.clone(), kickr.clone()]
    );
    assert_eq!(priority.order(Metric::HeartRate), &[strap]);
    assert!(priority.order(Metric::Cadence).is_empty());

    // Replacing power's order leaves heart rate alone.
    reopened
        .save_metric_priority(Metric::Power, std::slice::from_ref(&kickr))
        .unwrap();
    let after = SqliteStore::open_in_data_dir(&dir.0)
        .unwrap()
        .load_source_priority()
        .unwrap();
    assert_eq!(after.order(Metric::Power), &[kickr]);
    assert_eq!(
        after.order(Metric::HeartRate),
        &[DeviceId::new("ble:strap")]
    );

    // A corrupt metric word is a loud read error, not a silent default.
    let path = db_path(&dir);
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
            .unwrap();
        raw.execute(
            "UPDATE source_priority SET metric = 'spin' WHERE device_id = 'ble:strap'",
            [],
        )
        .unwrap();
    }
    let store = SqliteStore::open(&path).unwrap();
    let err = store
        .load_source_priority()
        .expect_err("a corrupt priority metric word must be a loud error");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.to_string().contains("source_priority.metric"), "{err}");
}

/// ANA-12 / BE-39: a fresh store has no max HR; a measured 185 survives a
/// reopen with the source `measured`; an estimate is stored as `estimated`;
/// another patch keeps the pair.
#[test]
fn max_hr_survives_reopening_with_its_source_and_no_default_exists() {
    let dir = TempDir::new("max-hr-reopen");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        assert_eq!(
            store.load().unwrap().max_hr,
            None,
            "ANA-12: no default max HR on a fresh store"
        );
        let saved = store
            .save(&SettingsPatch {
                max_hr: Some(MaxHr::measured(185).unwrap()),
                ..SettingsPatch::default()
            })
            .unwrap();
        assert_eq!(saved.max_hr, Some(MaxHr::measured(185).unwrap()));
        assert_eq!(saved.max_hr.unwrap().source(), MaxHrSource::Measured);
    }

    let reopened = SqliteStore::open(&path).unwrap();
    let loaded = reopened.load().unwrap();
    assert_eq!(
        loaded.max_hr,
        Some(MaxHr::measured(185).unwrap()),
        "the measured max HR survives a reopen with its source"
    );
    assert_eq!(loaded.max_hr.unwrap().source(), MaxHrSource::Measured);

    let mut reopened = reopened;
    let kept = reopened
        .save(&SettingsPatch {
            ftp_w: Some(Watt::new(240).unwrap()),
            ..SettingsPatch::default()
        })
        .unwrap();
    assert_eq!(
        kept.max_hr,
        Some(MaxHr::measured(185).unwrap()),
        "every other SettingsPatch write keeps the stored max HR"
    );

    let estimated = reopened
        .save(&SettingsPatch {
            max_hr: Some(MaxHr::estimated(186).unwrap()),
            ..SettingsPatch::default()
        })
        .unwrap();
    assert_eq!(estimated.max_hr, Some(MaxHr::estimated(186).unwrap()));
    assert_eq!(estimated.max_hr.unwrap().source(), MaxHrSource::Estimated);

    let raw = Connection::open(&path).unwrap();
    let (bpm, source): (i64, String) = raw
        .query_row(
            "SELECT max_hr_bpm, max_hr_source FROM settings WHERE id = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(bpm, 186);
    assert_eq!(source, "estimated", "the estimate is stored as an estimate");
}

/// ANA-12 / BE-39: the settings table keeps the max-HR pair consistent — a
/// bare `max_hr_bpm` without its source (or the reverse) is refused by the
/// table's own CHECK, not merely by adapter discipline.
#[test]
fn the_settings_table_refuses_a_half_set_max_hr_pair() {
    let dir = TempDir::new("max-hr-pair-check");
    let path = db_path(&dir);
    drop(SqliteStore::open(&path).unwrap());
    let raw = Connection::open(&path).unwrap();
    let err = raw
        .execute("UPDATE settings SET max_hr_bpm = 185 WHERE id = 1", [])
        .expect_err("a bpm without its source must be refused");
    assert!(err.to_string().contains("CHECK"), "{err}");
    let err = raw
        .execute(
            "UPDATE settings SET max_hr_source = 'measured' WHERE id = 1",
            [],
        )
        .expect_err("a source without its bpm must be refused");
    assert!(err.to_string().contains("CHECK"), "{err}");
}

/// ANA-12 / BE-39: a stored max HR outside 1…=255 bpm, a corrupt source word
/// or a half-set pair is a loud, permanent `PortError::Store` on read.
#[test]
fn a_corrupt_max_hr_is_a_loud_read_error_not_a_default() {
    let cases = [
        ("max_hr_bpm = 0, max_hr_source = 'measured'", "max_hr_bpm"),
        ("max_hr_bpm = 256, max_hr_source = 'measured'", "max_hr_bpm"),
        ("max_hr_bpm = 185, max_hr_source = 'auto'", "max_hr_source"),
        ("max_hr_bpm = 185, max_hr_source = NULL", "max_hr"),
        ("max_hr_bpm = NULL, max_hr_source = 'measured'", "max_hr"),
    ];
    for (update, column) in cases {
        let dir = TempDir::new("max-hr-corrupt");
        let path = db_path(&dir);
        drop(SqliteStore::open(&path).unwrap());
        {
            let raw = Connection::open(&path).unwrap();
            raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
                .unwrap();
            raw.execute_batch(&format!("UPDATE settings SET {update} WHERE id = 1;"))
                .unwrap_or_else(|e| panic!("plant {update}: {e}"));
        }
        let store = SqliteStore::open(&path).unwrap();
        let err = store
            .load()
            .expect_err(&format!("corrupt {update} must be a loud read error"));
        assert!(
            matches!(err, PortError::Store(_)),
            "{update}: expected a store error, got {err:?}"
        );
        assert!(err.is_permanent(), "{update}: not retryable");
        let message = err.to_string();
        assert!(
            message.contains("max_hr") && message.contains(column),
            "{update}: the error names the field {column}: {message}"
        );
    }
}

/// Migration 19 (operator request 2026-12-20): the athlete name survives a
/// reopen, the empty name clears it, a name the domain would not accept is
/// refused before the transaction, and the column's CHECK keeps a 41-character
/// name out of the table.
#[test]
fn athlete_name_survives_reopening_clears_and_keeps_its_limit() {
    let dir = TempDir::new("athlete-name");
    let path = db_path(&dir);

    {
        let mut store = SqliteStore::open(&path).unwrap();
        assert_eq!(
            store.load().unwrap().athlete_name,
            "",
            "a fresh store has no athlete name"
        );
        let saved = store
            .save(&SettingsPatch {
                athlete_name: Some("Ada Lovelace".to_string()),
                ..SettingsPatch::default()
            })
            .unwrap();
        assert_eq!(saved.athlete_name, "Ada Lovelace");
        assert!(
            saved.ftp_is_default,
            "writing the name leaves the FTP default flag alone"
        );
    }

    // Reopening reads the stored name back and keeps the other settings.
    let mut store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    assert_eq!(store.load().unwrap().athlete_name, "Ada Lovelace");

    // The longest accepted name is 40 characters, also with multi-byte chars.
    let longest = "ü".repeat(40);
    let saved = store
        .save(&SettingsPatch {
            athlete_name: Some(longest.clone()),
            ..SettingsPatch::default()
        })
        .unwrap();
    assert_eq!(saved.athlete_name, longest);

    // A non-normalised name (whitespace, control character, over-long) is
    // refused before the transaction and changes nothing.
    for unnormalised in [
        format!(" {longest}"),
        "Ada\nLovelace".to_string(),
        "x".repeat(41),
    ] {
        let err = store
            .save(&SettingsPatch {
                athlete_name: Some(unnormalised),
                ..SettingsPatch::default()
            })
            .expect_err("a non-normalised athlete name is refused");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
    }
    assert_eq!(store.load().unwrap().athlete_name, longest);

    // The empty string clears the name — no name, not a default.
    let cleared = store
        .save(&SettingsPatch {
            athlete_name: Some(String::new()),
            ..SettingsPatch::default()
        })
        .unwrap();
    assert_eq!(cleared.athlete_name, "");

    // The CHECK itself refuses a 41-character value written past the port.
    let raw = Connection::open(&path).unwrap();
    let err = raw
        .execute(
            "UPDATE settings SET athlete_name = ?1 WHERE id = 1",
            [("x".repeat(41))],
        )
        .expect_err("the CHECK keeps a 41-character name out of the table");
    assert!(
        err.to_string().contains("CHECK constraint"),
        "expected the CHECK constraint, got {err}"
    );
}
