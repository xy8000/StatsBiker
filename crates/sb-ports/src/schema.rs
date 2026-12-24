//! The schema version, the migration journal and the pre-migration rollback
//! (PLT-09, D-V4-13, BE-69).
//!
//! PLT-09 asks for a versioned store, forward migration and a **documented
//! rollback with a backup taken before migration**. The runner lives in the
//! store adapter (`sb-adapter-store`): `PRAGMA user_version` holds the schema
//! version, the numbered migrations apply at open, and before the first
//! pending migration of a **non-fresh** store the adapter takes a byte copy of
//! the database into `<data-dir>/backups/` and records the run in the
//! operational `schema_history` table. `docs/architecture/migrations.md` is
//! the written procedure.
//!
//! This port is the edge the use cases of BE-70 reach those facts through:
//! [`SchemaPort::schema_status`] answers the version the open database runs
//! at, the recorded runs and the newest backup; [`SchemaPort::rollback_pre_migration`]
//! puts the newest backup back over the database — a documented procedure
//! plus one port call (D-V4-13).
//!
//! **Rollback without a backup is refused, loudly.** A fresh store takes no
//! backup and a store that never migrated has nothing to roll back to: the
//! call answers a permanent [`PortError::Store`] naming the reason, so the
//! screen can say why and disable the action — it is never hidden (DSN-08).

use crate::error::PortError;

/// One migration run as the store recorded it (BE-69, PLT-09): the schema
/// version the run started from, the version it ended at, the instant it ran
/// and the pre-migration backup it took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaMigration {
    /// `PRAGMA user_version` as the run found it — `0` on a fresh store.
    pub from_version: u32,
    /// The version the run ended at: the newest migration the build shipped.
    pub to_version: u32,
    /// The epoch-millisecond instant the run committed.
    pub migrated_at_ms: i64,
    /// The pre-migration backup the run took, as the file name under
    /// `<data-dir>/backups/`; `None` for a run on a fresh store, which takes
    /// none (D-V4-13).
    pub backup_file: Option<String>,
}

/// The newest pre-migration backup a store holds (BE-69, PLT-09, D-V4-13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupInfo {
    /// The backup file's name —
    /// `statsbiker-v<version>-<YYYYMMDD-HHMMSS>.db` under
    /// `<data-dir>/backups/`.
    pub file_name: String,
    /// The schema version the backup itself holds: the version a rollback
    /// restores (`v<from>` of the DSN-08 rollback row).
    pub version: u32,
    /// The backup file's size in bytes.
    pub byte_count: u64,
    /// How many rides the backup holds — its stored ride records, the rides a
    /// tombstone deleted excluded — the count the rollback row names
    /// (`restores the v<version> store · <rides> rides`, DSN-08).
    pub rides: u32,
}

/// What the store answers about its schema (BE-69, PLT-09).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaStatus {
    /// The schema version the open database runs at (`PRAGMA user_version`).
    pub version: u32,
    /// Every recorded migration run, oldest first. Empty on a store from
    /// before migration 28, whose schema has no `schema_history` table yet.
    pub history: Vec<SchemaMigration>,
    /// The newest pre-migration backup, when the store holds one. `None` means
    /// a rollback has nothing to restore and is refused.
    pub backup: Option<BackupInfo>,
}

/// The schema version, the migration journal and the pre-migration rollback
/// (PLT-09, D-V4-13, BE-69).
pub trait SchemaPort {
    /// The store's schema status: the version it runs at, its recorded
    /// migration runs and the newest pre-migration backup.
    ///
    /// Read-only. A store the adapter cannot read — a corrupt `schema_history`
    /// row, an unreadable backup file — is a loud [`PortError::Store`] naming
    /// what is wrong, never a silent zero.
    fn schema_status(&self) -> Result<SchemaStatus, PortError>;

    /// Put the newest pre-migration backup back over the database and reopen
    /// it (D-V4-13: the documented procedure of
    /// `docs/architecture/migrations.md` plus this one port call).
    ///
    /// The store then reads the backup's schema version with every ride of
    /// that backup intact. **Refused loudly** with a permanent
    /// [`PortError::Store`] naming the reason when no backup exists; a corrupt
    /// backup is refused too, with the live database untouched. The backup
    /// file itself stays where it is, so a repeated rollback restores the same
    /// store.
    fn rollback_pre_migration(&mut self) -> Result<(), PortError>;
}
