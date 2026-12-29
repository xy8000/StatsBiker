//! Schema status and rollback contract (PLT-09, BE-70)

use sb_app::SchemaStatusView;
use serde::Serialize;
use ts_rs::TS;

/// The newest recorded migration run (BE-70, PLT-09, DSN-08 item 7): the
/// `Migrated — <date>, v<from> → v<to>` line's facts. The instant is epoch
/// milliseconds — the screen formats the date and time from it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SchemaMigrationDto {
    /// `user_version` as the run found it — `0` on a fresh store.
    pub from_version: u32,
    /// The version the run ended at.
    pub to_version: u32,
    /// The epoch-millisecond instant the run committed.
    pub migrated_at_epoch_ms: i64,
}

/// The newest pre-migration backup a rollback restores (BE-70, PLT-09,
/// DSN-08 item 7): the `Roll back to version <n> — restores the v<n> store ·
/// <N> rides` facts — the version the backup holds and how many rides the
/// backup file itself contains.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SchemaBackupDto {
    /// The schema version the backup holds — the version a rollback restores.
    pub version: u32,
    /// How many rides the backup contains (tombstoned rides excluded).
    pub rides: u32,
}

/// The answer of `schema_status {}` (BE-70, PLT-09, DSN-08 item 7): the
/// current schema version, the last migration run's facts, the newest
/// pre-migration backup and whether a rollback is offered. Without a backup
/// `backup` is `null`, `rollbackAvailable` is `false` and
/// `rollbackUnavailableReason` names the reason — the screen disables the
/// action and says why, it never hides the row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SchemaStatusDto {
    /// The schema version the open store runs at.
    pub version: u32,
    /// The newest recorded migration run, `null` when the store's journal
    /// carries no row.
    pub last_migration: Option<SchemaMigrationDto>,
    /// The newest pre-migration backup, `null` when the store holds none.
    pub backup: Option<SchemaBackupDto>,
    /// Whether a rollback is offered (exactly when a backup exists).
    pub rollback_available: bool,
    /// Why the rollback is not offered; `null` while it is offered.
    pub rollback_unavailable_reason: Option<String>,
}

/// The [`SchemaStatusDto`] of one status read: the current version, the last
/// migration's facts, the newest backup with its ride count, and the rollback
/// availability with its reason.
pub fn schema_status_dto(view: &SchemaStatusView) -> SchemaStatusDto {
    SchemaStatusDto {
        version: view.version,
        last_migration: view.last_migration.as_ref().map(|run| SchemaMigrationDto {
            from_version: run.from_version,
            to_version: run.to_version,
            migrated_at_epoch_ms: run.migrated_at_epoch_ms,
        }),
        backup: view.backup.as_ref().map(|backup| SchemaBackupDto {
            version: backup.version,
            rides: backup.rides,
        }),
        rollback_available: view.rollback_available,
        rollback_unavailable_reason: view.rollback_unavailable_reason.map(str::to_owned),
    }
}

/// The answer of `rollback_schema { confirmed }` (BE-70, PLT-09): the schema
/// version the store now runs at — the version of the backup that was put
/// back over the database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SchemaRollbackDto {
    /// The schema version the store reads after the rollback.
    pub version: u32,
}

/// The [`SchemaRollbackDto`] of one rollback: the restored schema version.
pub fn schema_rollback_dto(version: u32) -> SchemaRollbackDto {
    SchemaRollbackDto { version }
}

// --- Diagnostics and capability contract (RC-12: PLT-10, PLT-12) -------------
