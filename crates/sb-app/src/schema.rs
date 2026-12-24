//! The schema status and the pre-migration rollback use cases (BE-70, PLT-09,
//! D-V4-13, DSN-08).
//!
//! PLT-09 asks for a versioned store, forward migration and a documented
//! rollback with a backup taken before migration. The store adapter owns the
//! mechanics (`SchemaPort`: the version, the journal, the newest backup and
//! the rollback itself — BE-69, [`docs/architecture/migrations.md`]); this
//! module turns the port's answer into the facts the `Data & privacy` schema
//! block renders, after DSN-08 item 7:
//!
//! * `Schema — Version <n>` — [`SchemaStatusView::version`];
//! * `Migrated — <date>, v<from> → v<to>` — the **newest** recorded migration
//!   run ([`SchemaStatusView::last_migration`]) with its instant as epoch
//!   milliseconds; the screen formats the date and time from that number;
//! * `Roll back to version <n> — restores the v<n> store · <N> rides` — the
//!   newest pre-migration backup ([`SchemaStatusView::backup`]): the version
//!   the copy holds and **how many rides the copy itself contains**, both read
//!   from the store's backup file by the port, never counted from the live
//!   database (a ride recorded after the migration is not in the backup).
//! * **Without the backup the action is disabled and says why, never hidden**
//!   — [`SchemaStatusView::rollback_available`] is `false` and
//!   [`SchemaStatusView::rollback_unavailable_reason`] names the reason
//!   ([`NO_PRE_MIGRATION_BACKUP_REASON`]).
//!
//! [`rollback_schema`] refuses without the operator's explicit confirmation
//! (NFR-15, the delete and restore pattern) and otherwise calls the port's
//! [`sb_ports::SchemaPort::rollback_pre_migration`], answering the version the
//! store now runs at — the version of the backup that was put back. A store
//! without a backup is refused by the port with a permanent
//! [`sb_ports::PortError::Store`] naming the reason; the use case does not
//! retry and does not hide it.
//!
//! No adapter type appears here: the store is the [`SchemaPort`]. The status is
//! a read of stored facts — the port answers the version, the journal and the
//! backup, and no fact depends on the wall clock; the use case takes no
//! `ClockPort` (the plan named the signature `schema_status(store, clock)`; no
//! part of the answer is computed from "now", so the parameter would be dead).

use sb_ports::SchemaPort;

use crate::error::AppError;

/// The reason the schema block shows beside the disabled rollback action
/// (DSN-08: *"without the pre-migration backup the action is disabled and
/// says why, never hidden"*). A fresh store never migrated and takes no backup
/// (D-V4-13), and a store whose `backups/` folder holds no file has nothing a
/// rollback could restore.
pub const NO_PRE_MIGRATION_BACKUP_REASON: &str = "no pre-migration backup exists for this store";

/// The newest recorded migration run as the schema block names it (BE-70,
/// DSN-08): the version the run started from, the version it ended at and the
/// instant it committed as epoch milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchemaMigrationView {
    /// `user_version` as the run found it — `0` on a fresh store.
    pub from_version: u32,
    /// The version the run ended at.
    pub to_version: u32,
    /// The epoch-millisecond instant the run committed.
    pub migrated_at_epoch_ms: i64,
}

/// The newest pre-migration backup a rollback would restore (BE-70, DSN-08):
/// the schema version the copy holds and how many rides the copy contains —
/// the two facts of `Roll back to version <n> — restores the v<n> store · <N>
/// rides`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchemaBackupView {
    /// The schema version the backup file itself holds: the version a rollback
    /// restores.
    pub version: u32,
    /// How many rides the backup holds (its stored ride records, tombstoned
    /// rides excluded) — read from the backup file, not from the live store.
    pub rides: u32,
}

/// What the schema block renders (BE-70, PLT-09, DSN-08 item 7): the current
/// schema version, the last migration's facts, the newest pre-migration backup
/// and whether a rollback is offered — with the reason when it is not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaStatusView {
    /// The schema version the open store runs at.
    pub version: u32,
    /// The newest recorded migration run, `None` on a store whose
    /// `schema_history` carries no row (a store from before the journal whose
    /// rows were not carried by a restore — the full-store document excludes
    /// the journal, D-V4-13).
    pub last_migration: Option<SchemaMigrationView>,
    /// The newest pre-migration backup, `None` when the store holds none.
    pub backup: Option<SchemaBackupView>,
    /// Whether a rollback is offered: `true` exactly when a backup exists to
    /// restore.
    pub rollback_available: bool,
    /// Why the rollback is not offered — `Some` exactly when
    /// [`SchemaStatusView::rollback_available`] is `false`, so the screen can
    /// disable the action and say why instead of hiding it (DSN-08).
    pub rollback_unavailable_reason: Option<&'static str>,
}

/// Read the store's schema status (BE-70, PLT-09): the current version, the
/// newest migration run's from/to and instant, the newest pre-migration
/// backup with the ride count it holds, and the rollback availability with its
/// reason when there is no backup.
///
/// Read-only: nothing is written, migrated or rolled back. A store the
/// adapter cannot read (a corrupt journal row, a corrupt backup, an unusable
/// `backups/` folder) is a loud, non-retryable [`AppError::Port`] — the use
/// case never defaults a broken read to zeros.
pub fn schema_status(store: &dyn SchemaPort) -> Result<SchemaStatusView, AppError> {
    let status = store.schema_status()?;
    let last_migration = status.history.last().map(|run| SchemaMigrationView {
        from_version: run.from_version,
        to_version: run.to_version,
        migrated_at_epoch_ms: run.migrated_at_ms,
    });
    let backup = status.backup.as_ref().map(|info| SchemaBackupView {
        version: info.version,
        rides: info.rides,
    });
    let rollback_available = backup.is_some();
    Ok(SchemaStatusView {
        version: status.version,
        last_migration,
        backup,
        rollback_available,
        rollback_unavailable_reason: if rollback_available {
            None
        } else {
            Some(NO_PRE_MIGRATION_BACKUP_REASON)
        },
    })
}

/// Roll the store back to its newest pre-migration backup (BE-70, PLT-09,
/// D-V4-13) and answer the schema version the store now runs at.
///
/// **Refused without confirmation:** `confirmed: false` answers the
/// non-retryable [`AppError::SchemaRollbackNotConfirmed`] before the port is
/// called — nothing is read, restored or removed (NFR-15, the delete and
/// restore pattern).
///
/// With `confirmed: true` the port puts the newest backup back over the
/// database and reopens it without migrating it forward again
/// ([`SchemaPort::rollback_pre_migration`]); the restored version is then read
/// from the store itself, never assumed from the backup's name. A store with
/// no backup is refused by the port with a permanent
/// [`sb_ports::PortError::Store`] naming the reason; a corrupt backup is
/// refused with the live database untouched.
///
/// The running build is newer than the store it now holds: the operator closes
/// the app and goes back to the older build (`docs/architecture/migrations.md`
/// §5). Nothing here reloads or re-migrates the store.
pub fn rollback_schema(store: &mut dyn SchemaPort, confirmed: bool) -> Result<u32, AppError> {
    if !confirmed {
        return Err(AppError::SchemaRollbackNotConfirmed);
    }
    store.rollback_pre_migration()?;
    Ok(store.schema_status()?.version)
}
