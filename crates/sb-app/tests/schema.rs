//! BE-70 — the schema status and the pre-migration rollback use cases
//! (PLT-09, D-V4-13, DSN-08 item 7) over a `SchemaPort` double: the current
//! version, the newest migration run's from/to and instant, the newest
//! pre-migration backup with the ride count it holds, the rollback
//! availability with its reason, an unconfirmed rollback refused without the
//! port, a confirmed rollback answering the restored version, and a refusal
//! without a backup as a loud non-retryable error.

use sb_app::{AppError, NO_PRE_MIGRATION_BACKUP_REASON, rollback_schema, schema_status};
use sb_ports::{BackupInfo, PortError, SchemaMigration, SchemaPort, SchemaStatus};

/// A `SchemaPort` double holding the store's answer and recording every call.
struct FakeSchema {
    status: SchemaStatus,
    /// The version a rollback restores — what the store reads afterwards.
    restored_version: u32,
    status_error: Option<PortError>,
    rollback_error: Option<PortError>,
    rollback_calls: usize,
}

impl FakeSchema {
    fn new(status: SchemaStatus, restored_version: u32) -> Self {
        Self {
            status,
            restored_version,
            status_error: None,
            rollback_error: None,
            rollback_calls: 0,
        }
    }
}

impl SchemaPort for FakeSchema {
    fn schema_status(&self) -> Result<SchemaStatus, PortError> {
        if let Some(error) = &self.status_error {
            return Err(error.clone());
        }
        Ok(self.status.clone())
    }

    fn rollback_pre_migration(&mut self) -> Result<(), PortError> {
        self.rollback_calls += 1;
        if let Some(error) = &self.rollback_error {
            return Err(error.clone());
        }
        // The backup is put back: the store reads the backup's old version,
        // has no journal table and keeps the backup file.
        self.status = SchemaStatus {
            version: self.restored_version,
            history: Vec::new(),
            backup: self.status.backup.clone(),
        };
        Ok(())
    }
}

/// A store upgraded from 27 to 28 with two recorded runs, a backup of the
/// v27 store holding 47 rides.
fn upgraded_store() -> SchemaStatus {
    SchemaStatus {
        version: 28,
        history: vec![
            SchemaMigration {
                from_version: 0,
                to_version: 27,
                migrated_at_ms: 1_700_000_000_000,
                backup_file: None,
            },
            SchemaMigration {
                from_version: 27,
                to_version: 28,
                migrated_at_ms: 1_797_444_000_000,
                backup_file: Some("statsbiker-v27-20261212-054000.db".to_owned()),
            },
        ],
        backup: Some(BackupInfo {
            file_name: "statsbiker-v27-20261212-054000.db".to_owned(),
            version: 27,
            byte_count: 98_304,
            rides: 47,
        }),
    }
}

/// A fresh store at 28 with one run from 0 and no backup.
fn fresh_store() -> SchemaStatus {
    SchemaStatus {
        version: 28,
        history: vec![SchemaMigration {
            from_version: 0,
            to_version: 28,
            migrated_at_ms: 1_797_444_000_000,
            backup_file: None,
        }],
        backup: None,
    }
}

#[test]
fn the_status_answers_the_version_the_newest_run_and_the_backups_ride_count() {
    let store = FakeSchema::new(upgraded_store(), 27);

    let view = schema_status(&store).expect("the status reads");

    assert_eq!(view.version, 28, "the version the store runs at");
    let run = view.last_migration.expect("the newest run is named");
    assert_eq!(
        run.from_version, 27,
        "the newest run's from, not the first's"
    );
    assert_eq!(run.to_version, 28);
    assert_eq!(
        run.migrated_at_epoch_ms, 1_797_444_000_000,
        "the instant is epoch milliseconds"
    );
    let backup = view.backup.expect("the backup is named");
    assert_eq!(backup.version, 27, "the version the backup restores");
    assert_eq!(backup.rides, 47, "the ride count the backup holds");
    assert!(view.rollback_available, "a backup offers the rollback");
    assert_eq!(
        view.rollback_unavailable_reason, None,
        "no reason line while the rollback is offered"
    );
}

#[test]
fn a_store_without_a_backup_answers_no_backup_and_the_reason() {
    let store = FakeSchema::new(fresh_store(), 28);

    let view = schema_status(&store).expect("the status reads");

    assert_eq!(view.version, 28);
    assert_eq!(view.backup, None, "a fresh store holds no backup");
    assert!(!view.rollback_available, "the rollback is not offered");
    assert_eq!(
        view.rollback_unavailable_reason,
        Some(NO_PRE_MIGRATION_BACKUP_REASON),
        "the disabled action says why, never hidden"
    );
    assert!(
        !NO_PRE_MIGRATION_BACKUP_REASON.is_empty(),
        "the reason names something"
    );
}

#[test]
fn a_store_with_no_journal_row_answers_no_last_migration() {
    let store = FakeSchema::new(
        SchemaStatus {
            version: 28,
            history: Vec::new(),
            backup: None,
        },
        28,
    );

    let view = schema_status(&store).expect("the status reads");

    assert_eq!(view.version, 28);
    assert_eq!(view.last_migration, None, "nothing was journaled");
}

#[test]
fn an_unreadable_store_is_a_loud_non_retryable_error() {
    let mut store = FakeSchema::new(upgraded_store(), 27);
    store.status_error = Some(PortError::Store(
        "the backup file statsbiker-v27-20261212-054000.db is not a database".to_owned(),
    ));

    let error = schema_status(&store).expect_err("a corrupt backup is refused");

    assert!(!error.is_retryable(), "the refusal is permanent");
    assert!(
        error.to_string().contains("is not a database"),
        "the reason reaches the caller: {error}"
    );
}

#[test]
fn rollback_without_confirmation_refuses_and_changes_nothing() {
    let mut store = FakeSchema::new(upgraded_store(), 27);

    let error = rollback_schema(&mut store, false).expect_err("unconfirmed is refused");

    assert_eq!(error, AppError::SchemaRollbackNotConfirmed);
    assert!(!error.is_retryable(), "the refusal is permanent");
    assert!(
        error.to_string().contains("not confirmed"),
        "the message names the missing confirmation: {error}"
    );
    assert_eq!(store.rollback_calls, 0, "the port is never asked");
    assert_eq!(
        store.status.version, 28,
        "the store still runs the newer schema"
    );
}

#[test]
fn a_confirmed_rollback_restores_the_backup_and_answers_the_restored_version() {
    let mut store = FakeSchema::new(upgraded_store(), 27);

    let version = rollback_schema(&mut store, true).expect("the rollback restores");

    assert_eq!(version, 27, "the restored version is the backup's");
    assert_eq!(store.rollback_calls, 1, "the port was called exactly once");
    assert_eq!(
        store.status.version, 27,
        "the answer is read from the store after the rollback, not assumed"
    );
    let view = schema_status(&store).expect("the status reads after the rollback");
    assert_eq!(view.version, 27);
    assert_eq!(view.last_migration, None, "the old schema has no journal");
}

#[test]
fn a_refusal_without_a_backup_is_loud_and_non_retryable() {
    let mut store = FakeSchema::new(fresh_store(), 28);
    store.rollback_error = Some(PortError::Store(
        "rollback refused: no pre-migration backup exists".to_owned(),
    ));

    let error = rollback_schema(&mut store, true).expect_err("no backup is refused");

    assert!(
        matches!(error, AppError::Port(PortError::Store(_))),
        "the port's permanent store error is carried unchanged: {error:?}"
    );
    assert!(!error.is_retryable(), "the refusal is permanent");
    assert!(
        error.to_string().contains("no pre-migration backup exists"),
        "the reason is named: {error}"
    );
    assert_eq!(store.status.version, 28, "nothing changed");
}
