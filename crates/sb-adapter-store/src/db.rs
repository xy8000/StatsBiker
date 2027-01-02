//! The client's SQLite database (Q20, ADR-0007, PLT-17).
//!
//! One database file per client under the data dir (`<data-dir>/statsbiker.db`),
//! opened with `PRAGMA user_version` and numbered SQL migrations applied in a
//! transaction at open. `journal_mode = WAL` and `synchronous = FULL` give the
//! NFR-02/NFR-32/NFR-33 durability point a write returns from.
//!
//! v0.1 ships migration 1 (the athlete-settings table), migration 2 (the
//! insert-only ride record: header, devices, interventions and samples),
//! migration 3 (widening `ride_interventions.step_count` to the ride's step
//! count `d` range), migration 4 (the `ride_samples.speed_kmh` column of
//! ADR-0009), migration 5 (the per-metric `source_priority` table and the
//! `source_switch` intervention of BE-16), migration 6 (the
//! `remembered_devices` table of BE-17), migration 7 (the insert-only
//! `ride_gaps` table of BE-19), migration 8 (the insert-only
//! `ride_connection_log` table of BE-20) and migration 9 (the
//! `ride_headers.free_ride` flag of BE-22); migration 10 adds the one-row
//! `library_seed` marker behind the starter-template seeding of BE-23;
//! migration 11 adds the `planned_entries` table and the one-row
//! `last_ridden` value behind the planned list of BE-24 (WKT-20); migration
//! 12 adds `ride_headers.plan_checksum`, the checksum of the plan the ride
//! executed (BE-25, WKT-10); migration 13 adds the insert-only
//! `ride_finalisations` marker behind the unfinished-ride recovery of BE-27
//! and widens the `ride_gaps.cause` CHECK with `app_restart`; migration 14 adds
//! the insert-only `ride_plans` and `ride_plan_blocks` tables that store the
//! executed plan of a planned ride (BE-27 follow-up, DATA-01); migration 15
//! finishes that plan record (`workout_name`, `plan_checksum`, `ordinal`) and
//! replaces the finalisation marker with the finalisation index history reads
//! (`ended_at_ms`, `duration_ms`, `work_kj`, `avg_power_w`, `finalised_seq`,
//! `content_hash`, `finalised_at_ms`), backfilling the ended rides at upgrade
//! time (BE-32, DATA-02, DATA-03); migration 16 adds the athlete's max HR and
//! its source, the ride header's max-HR source and the insert-only
//! `ride_hr_zone_times` table (BE-39, ANA-12, Q35 = b), backfilling the rows
//! for finalised rides whose header carries a max HR; migration 17 adds the
//! `ride_merges` table behind duplicate detection and merge
//! (BE-41, DATA-07, Q36 = b); migration 18 adds the `settings.retention_policy` setting, the insert-only `ride_deletions` tombstone table and replaces every ride table's `no_delete` trigger with the tombstone-conditioned form of ADR-0004 as amended ("immutable while it exists; deletion only through the explicit confirmed path", BE-42, DATA-09, Q30 = a); migration 19 adds `settings.athlete_name` (operator request 2026-12-20); migration 20 adds the typed `sync_switches` table behind [`SyncSwitchesPort`](sb_ports::SyncSwitchesPort) (BE-53, SYNC-16); migration 21 adds `sync_queue`, `ride_sync_state` and the append-only `sync_audit_log` behind [`SyncQueuePort`](sb_ports::SyncQueuePort) (BE-58, SYNC-02, SYNC-07, D-V4-11, ADR-0023); migration 22 adds the typed `sync_credentials` table behind [`SyncCredentialsPort`](sb_ports::SyncCredentialsPort) — the keystore reference and the key's last four characters, never the key (BE-61, SYNC-09, D-V4-12); migration 23 adds the conflict record behind [`SyncQueuePort`](sb_ports::SyncQueuePort) — `ride_sync_conflicts` and the insert-only `ride_sync_conflict_fields` evidence (BE-65, SYNC-05, D-V4-11); migration 24 replaces the conflict-field `no_delete` trigger with its tombstone-conditioned form so the confirmed delete clears the ride's working sync rows with its tombstone (BE-67, SYNC-13); migration 25 adds the typed `sync_remote_checks` table behind [`SyncRemoteCheckPort`](sb_ports::SyncRemoteCheckPort) — the per-destination instant of the last remote-check pass (BE-65 follow-up, SYNC-05); migration 26 adds the typed `trainer_gear_watts` table behind [`TrainerGearWattsPort`](sb_ports::TrainerGearWattsPort) (WKT-26); migration 27 adds the starter-seed identity ledger `library_seed_starters` (#335, WKT-24): one row per starter identity already handed to the folder, backfilled with the four pre-#285 identities for a store carrying the migration-10 `library_seed` marker, so a later-added starter is written once on upgrade while a deleted starter stays deleted; migration 28 adds the operational `schema_history` table behind [`SchemaPort`](sb_ports::SchemaPort) (BE-69, PLT-09, D-V4-13): one row per migration run — from, to, the instant and the pre-migration backup's file name — written in the run's last transaction, while the run takes its byte copy of the database into `<data-dir>/backups/` before the first pending migration of a non-fresh store and the rollback restores the newest backup over the database (`docs/architecture/migrations.md`); migration 29 adds the operational one-row `setup_state` table behind the setup use case's `first_run_done` setting (BE-79, PLT-21, §8.11, Q47 = a: `0` on a fresh store, set to `1` by `complete_setup`, excluded from the full-store document as an operational row); migration 30 widens the sync tables' destination CHECK with the `strava` word (BE-80, SYNC-11: every sync table of migrations 20–25 is rebuilt with `destination IN ('intervals', 'strava')`, its rows, indexes and triggers kept); migration 31 adds the typed `sync_field_mapping` table behind [`SyncFieldMappingPort`](sb_ports::SyncFieldMappingPort) — the per-destination field mapping of SYNC-12 (BE-81): the four fields name, description, privacy and sport type, each with its source value and its opt-out, no JSON blob, a missing row reads as the drawn DSN-07 defaults; migration 32 adds the provenance of an imported ride to `ride_headers` (BE-82, SYNC-10, DATA-11, ANA-10): the three typed columns `import_source` (`garmin`), `import_activity_id` and `import_format` (`json` | `fit`), set together on an imported ride and NULL on a ride this app recorded, with an insert-only trigger refusing a partly set provenance; migration 33 adds the pull-only Garmin Connect import (BE-83, SYNC-10): the `garmin` destination word on the two tables every destination has (`sync_switches`, `sync_credentials`, both rebuilt with the widened CHECK and their rows kept), the append-only `import_audit` log (one row per activity the run pulled: its source id, its own start, the ride it became and what became of it) and the `import_state` watermark (the newest activity start a completed run listed); migration 36 adds the four cluster-replication tables of the replication slice (CLU-20, CLU-21, CLU-22, PLT-06) — `cluster_replication_meta`, `cluster_replication_tombstones`, `cluster_replication_cursors` (foreign key on `cluster_peers` `ON DELETE CASCADE`) and `cluster_replication_replaced` (`docs/planning/cluster-sync-plan.md` §4.3). **migration 39** (2026-12-29 operator decision, plan §10.12: no replaced-value statement) drops `cluster_replication_replaced` again; a newer scalar applies silently, so the table has no writer and no reader. Each is a new numbered
//! `migrations/NNNN_*.sql` file plus an entry in [`MIGRATIONS`]. A shipped
//! migration is never edited.
//!
//! PLT-09's full migration surface is v0.4 (BE-69): numbered, transactional,
//! `user_version`-checked; a byte copy of the database before the first
//! pending migration of a non-fresh store, the `schema_history` journal and
//! the documented rollback (`docs/architecture/migrations.md`).

use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use sb_ports::PortError;

/// The one database file under the application data directory (Q20, §15).
pub const DATABASE_FILE_NAME: &str = "statsbiker.db";

/// How long one SQLite connection waits for a write lock another connection
/// (a second StatsBiker instance, #282) holds before it answers
/// `database is locked`. Longer than any single commit or checkpoint and
/// shorter than the 5 s resume lead-in, so a real stand-off surfaces as an
/// error instead of a hang.
pub const BUSY_TIMEOUT: Duration = Duration::from_millis(3_000);

/// How long an opening instance waits for another instance's migration run
/// before giving up (#282 R2): a migration run is many short transactions,
/// each committed on its own, so the wait can span the whole run — longer
/// than any single commit or checkpoint the `BUSY_TIMEOUT` covers. A lock
/// held for the whole budget still fails loudly with `database is locked`.
const MIGRATION_WAIT: Duration = Duration::from_secs(30);

/// A Rust step that runs inside the migration transaction after its SQL.
type MigrationBackfill = fn(&SqliteStore, &rusqlite::Transaction<'_>) -> Result<(), PortError>;

/// One numbered migration. The SQL is embedded so the binary carries its
/// schema and cannot run a migration the build did not ship. `backfill` is an
/// optional Rust step that runs inside the same transaction after the SQL —
/// migration 15 uses it to compute the finalisation index rows with
/// `summarize_ride`, which plain SQL cannot do faithfully (BE-32), and
/// migration 16 to compute the HR-zone times of the rides already finalised
/// (BE-39, Q35 = b).
struct Migration {
    version: u32,
    sql: &'static str,
    backfill: Option<MigrationBackfill>,
}

/// The numbered migrations in order. Appending a migration means a new entry
/// with the next version and a new SQL file; versions are contiguous from 1.
const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        sql: include_str!("../migrations/0001_settings.sql"),
        backfill: None,
    },
    Migration {
        version: 2,
        sql: include_str!("../migrations/0002_ride_record.sql"),
        backfill: None,
    },
    Migration {
        version: 3,
        sql: include_str!("../migrations/0003_intervention_step_count.sql"),
        backfill: None,
    },
    Migration {
        version: 4,
        sql: include_str!("../migrations/0004_sample_speed.sql"),
        backfill: None,
    },
    Migration {
        version: 5,
        sql: include_str!("../migrations/0005_source_priority_and_source_switch.sql"),
        backfill: None,
    },
    Migration {
        version: 6,
        sql: include_str!("../migrations/0006_remembered_devices.sql"),
        backfill: None,
    },
    Migration {
        version: 7,
        sql: include_str!("../migrations/0007_ride_gaps.sql"),
        backfill: None,
    },
    Migration {
        version: 8,
        sql: include_str!("../migrations/0008_ride_connection_log.sql"),
        backfill: None,
    },
    Migration {
        version: 9,
        sql: include_str!("../migrations/0009_ride_header_free_ride.sql"),
        backfill: None,
    },
    Migration {
        version: 10,
        sql: include_str!("../migrations/0010_library_seed.sql"),
        backfill: None,
    },
    Migration {
        version: 11,
        sql: include_str!("../migrations/0011_planned_entries.sql"),
        backfill: None,
    },
    Migration {
        version: 12,
        sql: include_str!("../migrations/0012_ride_header_plan_checksum.sql"),
        backfill: None,
    },
    Migration {
        version: 13,
        sql: include_str!("../migrations/0013_ride_finalisation_and_restart_gap.sql"),
        backfill: None,
    },
    Migration {
        version: 14,
        sql: include_str!("../migrations/0014_ride_plan.sql"),
        backfill: None,
    },
    Migration {
        version: 15,
        sql: include_str!("../migrations/0015_ride_plan_and_finalisation_index.sql"),
        backfill: Some(SqliteStore::backfill_finalisations),
    },
    Migration {
        version: 16,
        sql: include_str!("../migrations/0016_max_hr_and_hr_zone_times.sql"),
        backfill: Some(SqliteStore::backfill_hr_zone_times),
    },
    Migration {
        version: 17,
        sql: include_str!("../migrations/0017_ride_merges.sql"),
        backfill: None,
    },
    Migration {
        version: 18,
        sql: include_str!("../migrations/0018_retention_and_ride_deletions.sql"),
        backfill: None,
    },
    Migration {
        version: 19,
        sql: include_str!("../migrations/0019_athlete_name.sql"),
        backfill: None,
    },
    Migration {
        version: 20,
        sql: include_str!("../migrations/0020_sync_switches.sql"),
        backfill: None,
    },
    Migration {
        version: 21,
        sql: include_str!("../migrations/0021_sync_queue_and_audit.sql"),
        backfill: None,
    },
    Migration {
        version: 22,
        sql: include_str!("../migrations/0022_sync_credentials.sql"),
        backfill: None,
    },
    Migration {
        version: 23,
        sql: include_str!("../migrations/0023_sync_conflicts.sql"),
        backfill: None,
    },
    Migration {
        version: 24,
        sql: include_str!("../migrations/0024_sync_delete_tombstone.sql"),
        backfill: None,
    },
    Migration {
        version: 25,
        sql: include_str!("../migrations/0025_sync_remote_check.sql"),
        backfill: None,
    },
    Migration {
        version: 26,
        sql: include_str!("../migrations/0026_trainer_gear_watts.sql"),
        backfill: None,
    },
    Migration {
        version: 27,
        sql: include_str!("../migrations/0027_library_seed_starters.sql"),
        backfill: None,
    },
    Migration {
        version: 28,
        sql: include_str!("../migrations/0028_schema_history.sql"),
        backfill: None,
    },
    Migration {
        version: 29,
        sql: include_str!("../migrations/0029_setup_state.sql"),
        backfill: None,
    },
    Migration {
        version: 30,
        sql: include_str!("../migrations/0030_strava_destination.sql"),
        backfill: None,
    },
    Migration {
        version: 31,
        sql: include_str!("../migrations/0031_sync_field_mapping.sql"),
        backfill: None,
    },
    Migration {
        version: 32,
        sql: include_str!("../migrations/0032_ride_import_provenance.sql"),
        backfill: None,
    },
    Migration {
        version: 33,
        sql: include_str!("../migrations/0033_garmin_import.sql"),
        backfill: None,
    },
    Migration {
        version: 34,
        sql: include_str!("../migrations/0034_athlete_values.sql"),
        backfill: None,
    },
    Migration {
        version: 35,
        sql: include_str!("../migrations/0035_cluster_devices.sql"),
        backfill: None,
    },
    Migration {
        version: 36,
        sql: include_str!("../migrations/0036_cluster_replication.sql"),
        backfill: None,
    },
    Migration {
        version: 37,
        sql: include_str!("../migrations/0037_ride_discard.sql"),
        backfill: None,
    },
    Migration {
        version: 38,
        sql: include_str!("../migrations/0038_cluster_link_state.sql"),
        backfill: None,
    },
    Migration {
        version: 39,
        sql: include_str!("../migrations/0039_drop_cluster_replication_replaced.sql"),
        backfill: None,
    },
    Migration {
        version: 40,
        sql: include_str!("../migrations/0040_cluster_session.sql"),
        backfill: None,
    },
    Migration {
        version: 41,
        sql: include_str!("../migrations/0041_drop_unfinished_ride_meta.sql"),
        backfill: None,
    },
];

/// The schema version this build migrates to (the newest entry of
/// [`MIGRATIONS`]) — stored on the open store so a read can tell whether a
/// table a later migration created exists yet (BE-42: the tombstone guard).
/// Public so a test (the laptop's diagnostics surface) reads the one number
/// the store owns instead of hard-coding it beside a migration.
pub const CURRENT_SCHEMA_VERSION: u32 = 41;

/// The one journal row a migration run records in `schema_history` (BE-69,
/// PLT-09, D-V4-13): the version the run started from, the version it ended
/// at, the instant it ran and the pre-migration backup it took (`NULL` on a
/// fresh store, which takes none). `schema_history` is created by migration
/// 28, so the row goes in the run's **last** transaction — a run that fails
/// halfway leaves no row for the steps that did not reach the end, and the
/// backup of the run's start version stays for the rollback.
const INSERT_SCHEMA_HISTORY: &str = "INSERT INTO schema_history \
     (from_version, to_version, migrated_at_ms, backup_file) VALUES (?1, ?2, ?3, ?4)";

/// What one migration run remembers while it walks its pending migrations: the
/// version it started from, the instant it ran and the backup it took.
struct MigrationRun {
    from_version: u32,
    migrated_at_ms: i64,
    backup_file: Option<String>,
}

/// The replication stamping context of the store (replication plan §4.5): the
/// injected clock (the shell passes `ClockPort::epoch_millis`), the cached own
/// device id of `cluster_self` and the last HLC issued — the clock never runs
/// backwards. Nothing here is persisted: the last stamp is read back from the
/// meta and tombstone rows on the first stamp after a restart.
#[derive(Default)]
struct ReplicationStamp {
    clock: Option<std::sync::Arc<dyn Fn() -> i64 + Send + Sync>>,
    device_id: Option<String>,
    last: Option<sb_ports::Hlc>,
}

/// The local store's database handle.
///
/// Holds the SQLite connection: athlete settings live in its `settings` table
/// behind [`SettingsPort`](sb_ports::SettingsPort) (BE-01), and the ride record
/// lives in the insert-only ride tables behind
/// [`RideLogPort`](sb_ports::RideLogPort) (BE-03).
pub struct SqliteStore {
    conn: Connection,
    /// The database file the store was opened on, kept so the shell can open
    /// a second independent connection to the same file (BE-62: the sync
    /// runner's queue writes need `&mut`, while the ride reads borrow the
    /// first handle).
    path: std::path::PathBuf,
    /// The schema version the open store runs at, set once `migrate` has
    /// brought the database to [`CURRENT_SCHEMA_VERSION`]. `0` while the
    /// migrations run, so a backfill that reads a ride (migration 15/16)
    /// never queries a table a later migration has not created yet.
    schema_version: u32,
    /// The replication stamping context (migration 36): the clock of the
    /// local HLC tick (`set_replication_clock`). `None` until the shell
    /// installs it — a store without the clock stamps no local change.
    replication: Mutex<ReplicationStamp>,
}

impl SqliteStore {
    /// Open the database at `path` (creating parent directories and the file
    /// if needed), set the durability pragmas and apply pending migrations.
    ///
    /// A database written by a newer schema version is refused with a loud
    /// error — never opened on a guess (PLT-09 forward rule). Before the first
    /// pending migration of a non-fresh store the run takes the pre-migration
    /// byte copy into `<data-dir>/backups/` and records the run in
    /// `schema_history` (BE-69, PLT-09, D-V4-13).
    pub fn open(path: impl AsRef<Path>) -> Result<Self, PortError> {
        Self::open_with_stage(path, &|_| {})
    }

    /// [`SqliteStore::open`] with a start-stage callback (#755): reports
    /// `store-open-started`, `store-lock-wait` (on the first busy wait),
    /// `migration-<n>` per pending migration, and `store-ready`. Stage words
    /// only — no path, no SQL, no error text.
    pub fn open_with_stage(
        path: impl AsRef<Path>,
        stage: &dyn Fn(&str),
    ) -> Result<Self, PortError> {
        stage("store-open-started");
        let store = Self::connect_with_stage(path.as_ref(), stage)?;
        store.migrate_with_stage(None, stage)?;
        // `migrate` brings the file to the newest migration (or refuses a
        // newer schema), so from here on the store runs at the current schema.
        let store = Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            ..store
        };
        stage("store-ready");
        Ok(store)
    }

    /// Open the database file, set the durability pragmas and answer the
    /// handle **before** the migrations run (BE-69: the migration runner — and
    /// its unit test — work from here; a backfill reading the store during the
    /// migrations relies on `schema_version` still being `0`).
    fn connect(path: &Path) -> Result<Self, PortError> {
        Self::connect_with_stage(path, &|_| {})
    }

    fn connect_with_stage(path: &Path, stage: &dyn Fn(&str)) -> Result<Self, PortError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(db_io_error)?;
        }
        let conn = Connection::open(path).map_err(db_error)?;
        // #282: several instances may use the same file. Every write waits
        // briefly for the other connection's lock instead of failing at once.
        conn.busy_timeout(BUSY_TIMEOUT)
            .map_err(|e| PortError::Store(format!("sqlite: busy_timeout: {e}")))?;
        // Read the journal mode first: setting WAL on a file another process
        // is using takes an exclusive lock for nothing when it is already WAL.
        let mode: String = conn
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .map_err(|e| PortError::Store(format!("sqlite: read journal_mode: {e}")))?;
        if !mode.eq_ignore_ascii_case("wal") {
            // SQLite answers SQLITE_BUSY for a journal-mode change without
            // invoking the busy handler, so two first starts on a fresh file
            // are retried here inside the same 3 s budget (#282).
            let deadline = std::time::Instant::now() + BUSY_TIMEOUT;
            let mut reported_wait = false;
            loop {
                match conn.pragma_update(None, "journal_mode", "WAL") {
                    Ok(()) => break,
                    Err(error) if sqlite_busy(&error) && std::time::Instant::now() < deadline => {
                        if !reported_wait {
                            stage("store-lock-wait");
                            reported_wait = true;
                        }
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    Err(error) => {
                        return Err(PortError::Store(format!(
                            "sqlite: set journal_mode: {error}"
                        )));
                    }
                }
            }
        }
        conn.pragma_update(None, "synchronous", "FULL")
            .map_err(db_error)?;
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(db_error)?;
        Ok(Self {
            conn,
            path: path.to_path_buf(),
            schema_version: 0,
            replication: Mutex::new(ReplicationStamp::default()),
        })
    }

    /// Open `<data_dir>/statsbiker.db` — the one database of Q20/§15. The
    /// adapter does not decide where the data dir is; the caller passes it.
    pub fn open_in_data_dir(data_dir: impl AsRef<Path>) -> Result<Self, PortError> {
        Self::open_in_data_dir_with_stage(data_dir, &|_| {})
    }

    /// [`SqliteStore::open_in_data_dir`] with the start-stage callback (#755).
    pub fn open_in_data_dir_with_stage(
        data_dir: impl AsRef<Path>,
        stage: &dyn Fn(&str),
    ) -> Result<Self, PortError> {
        Self::open_with_stage(data_dir.as_ref().join(DATABASE_FILE_NAME), stage)
    }

    /// Open a second, independent connection to the same database file
    /// (BE-62): the shell's sync runner writes the queue and the credential
    /// record through `&mut self` while the ride reads borrow the first
    /// handle, so the composition root holds two handles on the one file.
    /// Every connection is WAL and waits on the busy timeout, so the two see
    /// each other's committed rows (no write here is held open across a call).
    pub fn reopen(&self) -> Result<Self, PortError> {
        let store = Self::open(&self.path)?;
        // The replication clock belongs to the device, not to one connection:
        // a reopened handle (the sync queue, the engine's log, the cluster's
        // replication store) stamps with the same clock as the one it came
        // from — a handle without a clock stamps no local change at all.
        let clock = self
            .replication
            .lock()
            .ok()
            .and_then(|stamp| stamp.clock.as_ref().map(std::sync::Arc::clone));
        if let Some(clock) = clock {
            store.set_replication_clock(clock);
        }
        Ok(store)
    }

    /// Install the replication clock (replication plan §4.5): the shell
    /// passes this device's clock (`ClockPort::epoch_millis`), the tests a
    /// fixed one. Without it the store stamps no local change — the records
    /// still travel on the first contact from `seed_missing_meta`.
    pub fn set_replication_clock(&self, clock: std::sync::Arc<dyn Fn() -> i64 + Send + Sync>) {
        if let Ok(mut stamp) = self.replication.lock() {
            stamp.clock = Some(clock);
        }
    }

    /// The current instant of the installed replication clock (the wall clock
    /// when none is installed) — for the queue instants the store sets itself
    /// (the owner's upload queue loop of plan §10.7).
    pub(crate) fn clock_now_ms(&self) -> i64 {
        let clock = self
            .replication
            .lock()
            .ok()
            .and_then(|stamp| stamp.clock.as_ref().map(std::sync::Arc::clone));
        match clock {
            Some(clock) => clock(),
            None => std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
                .unwrap_or(0),
        }
    }

    /// The local HLC of the next change this store stamps: `None` when no
    /// clock was installed or no cluster identity exists yet (a store that
    /// never joined a cluster stamps nothing).
    pub(crate) fn next_local_hlc(&self) -> Result<Option<sb_ports::Hlc>, PortError> {
        let mut stamp = self
            .replication
            .lock()
            .map_err(|_| PortError::Store("replication stamp lock".to_string()))?;
        let Some(clock) = stamp.clock.as_ref().map(std::sync::Arc::clone) else {
            return Ok(None);
        };
        if stamp.device_id.is_none() {
            let device_id: Option<String> = self
                .conn
                .query_row(
                    "SELECT device_id FROM cluster_self WHERE id = 1",
                    [],
                    |row| row.get(0),
                )
                .optional()
                .map_err(db_error)?;
            match device_id {
                Some(device_id) if !device_id.trim().is_empty() => {
                    stamp.device_id = Some(device_id);
                }
                _ => return Ok(None),
            }
        }
        let device_id = stamp.device_id.clone().unwrap_or_default();
        if stamp.last.is_none() {
            stamp.last = self.newest_own_hlc(&device_id)?;
        }
        let now_ms = u64::try_from(clock().max(0)).unwrap_or(0);
        let hlc = sb_ports::Hlc::tick(stamp.last.as_ref(), now_ms, &device_id);
        stamp.last = Some(hlc.clone());
        Ok(Some(hlc))
    }

    /// The newest HLC this device itself ever wrote (meta rows and
    /// tombstones) — the floor of the next tick after a restart.
    fn newest_own_hlc(&self, device_id: &str) -> Result<Option<sb_ports::Hlc>, PortError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT hlc_phys_ms, hlc_logical, origin_device_id FROM cluster_replication_meta \
                 WHERE origin_device_id = ?1 \
                 UNION ALL \
                 SELECT hlc_phys_ms, hlc_logical, origin_device_id FROM cluster_replication_tombstones \
                 WHERE origin_device_id = ?1",
            )
            .map_err(db_error)?;
        let rows = stmt
            .query_map(params![device_id], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(db_error)?;
        let mut newest: Option<sb_ports::Hlc> = None;
        for row in rows {
            let (phys, logical, device) = row.map_err(db_error)?;
            let hlc = sb_ports::Hlc {
                phys_ms: u64::try_from(phys).unwrap_or(0),
                logical: u32::try_from(logical).unwrap_or(0),
                device_id: device,
            };
            if newest
                .as_ref()
                .map(|current| hlc.beats(current))
                .unwrap_or(true)
            {
                newest = Some(hlc);
            }
        }
        Ok(newest)
    }

    /// The data directory the store's database file lives in (BE-73): the
    /// parent of [`Self::path`], so the shell can open the template folder
    /// beside the database and restore into the directory its store belongs
    /// to. `None` only for a bare relative file name with no directory part.
    pub fn data_dir(&self) -> Option<&Path> {
        self.path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
    }

    pub(crate) fn conn(&self) -> &Connection {
        &self.conn
    }

    pub(crate) fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    /// Begin one write transaction with `BEGIN IMMEDIATE` (#282 R1, issue
    /// 518): the write lock is taken up front, so a second connection's write
    /// waits through `busy_timeout` for this transaction to commit instead of
    /// a read-then-write transaction failing at once with `database is locked`
    /// (`SQLITE_BUSY_SNAPSHOT`) after the other connection committed between
    /// its read and its write. The sync engine runs its writes on its own
    /// connections beside the session lane's, both on the one database file.
    pub(crate) fn write_tx(&mut self) -> Result<Transaction<'_>, rusqlite::Error> {
        self.conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
    }

    /// The database file this store is opened on (BE-69: the rollback works
    /// on the file beside the connection).
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// Reopen the connection on the same database file **without** applying a
    /// migration: the rollback puts an older store back over the file and
    /// keeps that schema open, reading the restored version from the file
    /// itself (BE-69, PLT-09).
    pub(crate) fn reopen_without_migrating(&mut self) -> Result<(), PortError> {
        let reopened = Self::connect(&self.path)?;
        self.conn = reopened.conn;
        self.schema_version = pragma_version(&self.conn)?;
        Ok(())
    }

    /// Whether the open store runs at a schema that carries `ride_deletions`
    /// (migration 18, BE-42). False only while the migrations still run — the
    /// migration 15 and 16 backfills read ride records through this store
    /// before migration 18 has created the tombstone table.
    pub(crate) fn has_ride_deletions(&self) -> bool {
        self.schema_version >= CURRENT_SCHEMA_VERSION
    }

    /// Apply every migration newer than `PRAGMA user_version`, one step at a
    /// time, each under its own `BEGIN IMMEDIATE` write lock: the version is
    /// read **inside** the transaction, so a second instance that raced for the
    /// same older file waits on the lock, then sees the version the first one
    /// committed and skips what is already applied (#282). The "newer than
    /// supported" check runs after the lock is held too, so it never reads a
    /// stale version while another writer migrates.
    ///
    /// **The pre-migration backup and the journal row (BE-69, PLT-09,
    /// D-V4-13).** Before the first pending migration of a **non-fresh** store
    /// (`user_version > 0`; a fresh store takes no backup) the run takes the
    /// byte copy of the database into `<data-dir>/backups/` — **after** the
    /// write lock is held and **before** any migration SQL runs, so the copy is
    /// the committed pre-run state and no other instance can have migrated
    /// between the version read and the copy. The run's last transaction
    /// (the one that reaches the build's newest migration, `schema_history`'s
    /// own for the run that crosses 28) records the run's one
    /// `schema_history` row: from, to, the instant and the backup's file name.
    /// A step that fails rolls its transaction back: no row is written and the
    /// backup stays where it is for [`SchemaPort::rollback_pre_migration`].
    ///
    /// The transaction is unchecked on `&Connection` so the optional Rust
    /// backfill can still read the store through `&self` inside the same
    /// transaction (migration 15, BE-32): a failure rolls the schema change and
    /// the backfilled rows back together.
    ///
    /// `probe` is the unit test's window into the open transaction (`None` in
    /// every production open): it runs once per migration, after the backup is
    /// in place and before that migration's SQL.
    ///
    /// [`SchemaPort::rollback_pre_migration`]: sb_ports::SchemaPort::rollback_pre_migration
    #[cfg(test)]
    fn migrate(&self, probe: Option<&dyn Fn(u32)>) -> Result<(), PortError> {
        self.migrate_with_stage(probe, &|_| {})
    }

    fn migrate_with_stage(
        &self,
        probe: Option<&dyn Fn(u32)>,
        stage: &dyn Fn(&str),
    ) -> Result<(), PortError> {
        let conn = self.conn();
        let target = MIGRATIONS.last().map_or(0, |m| m.version);
        // The run, once its first pending migration is found.
        let mut run: Option<MigrationRun> = None;
        // A second starting instance may find every short migration
        // transaction of the first one in a row; one busy-timeout window is
        // sized for a single commit, so the begin is retried across the
        // migration-run budget instead of failing on the first busy (#282 R2).
        loop {
            let tx = begin_immediate(conn, MIGRATION_WAIT, stage)?;
            let current: i64 = tx
                .query_row("PRAGMA user_version", [], |row| row.get(0))
                .map_err(db_error)?;
            if current < 0 {
                return Err(PortError::Store(format!(
                    "database schema version {current} is invalid"
                )));
            }
            if current > i64::from(target) {
                return Err(PortError::Store(format!(
                    "database schema version {current} is newer than supported {target}"
                )));
            }
            let current = current as u32;
            let Some(migration) = MIGRATIONS.iter().find(|m| m.version == current + 1) else {
                tx.commit().map_err(db_error)?;
                return Ok(());
            };
            debug_assert_eq!(
                migration.version,
                MIGRATIONS
                    .iter()
                    .position(|m| std::ptr::eq(m, migration))
                    .map_or(0, |index| index as u32 + 1),
                "migrations are numbered from 1 without gaps"
            );
            if run.is_none() {
                // The run's first pending migration: the version it starts
                // from (read under the lock) and the backup of that store —
                // none at version 0, the fresh store.
                let migrated_at_ms = crate::schema::now_epoch_ms();
                let backup_file = if current > 0 {
                    Some(crate::schema::take_pre_migration_backup(
                        &self.path,
                        current,
                        migrated_at_ms,
                    )?)
                } else {
                    None
                };
                run = Some(MigrationRun {
                    from_version: current,
                    migrated_at_ms,
                    backup_file,
                });
            }
            stage(&format!("migration-{}", migration.version));
            if let Some(probe) = probe {
                probe(migration.version);
            }
            tx.execute_batch(migration.sql)
                .map_err(|e| PortError::Store(format!("migration {}: {e}", migration.version)))?;
            if let Some(backfill) = migration.backfill {
                backfill(self, &tx)?;
            }
            tx.pragma_update(None, "user_version", i64::from(migration.version))
                .map_err(db_error)?;
            if migration.version == target
                && let Some(run) = &run
            {
                tx.execute(
                    INSERT_SCHEMA_HISTORY,
                    params![
                        run.from_version,
                        migration.version,
                        run.migrated_at_ms,
                        run.backup_file.as_deref()
                    ],
                )
                .map_err(|e| PortError::Store(format!("schema_history: {e}")))?;
            }
            tx.commit().map_err(db_error)?;
        }
    }
}

/// Begin the migration's `IMMEDIATE` write transaction, retrying while
/// another connection holds the lock, for at most `wait` (#282 R2). A lock
/// held past the budget answers the store error instead of hanging.
fn begin_immediate<'conn>(
    conn: &'conn Connection,
    wait: Duration,
    stage: &dyn Fn(&str),
) -> Result<Transaction<'conn>, PortError> {
    let deadline = std::time::Instant::now() + wait;
    let mut reported_wait = false;
    loop {
        match Transaction::new_unchecked(conn, TransactionBehavior::Immediate) {
            Ok(tx) => return Ok(tx),
            Err(error) if sqlite_busy(&error) && std::time::Instant::now() < deadline => {
                if !reported_wait {
                    stage("store-lock-wait");
                    reported_wait = true;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(error) => {
                return Err(PortError::Store(format!(
                    "sqlite: begin immediate: {error}"
                )));
            }
        }
    }
}

pub(crate) fn db_error(e: rusqlite::Error) -> PortError {
    PortError::Store(format!("sqlite: {e}"))
}

/// The schema version the open database records (`PRAGMA user_version`), as
/// the `u32` a migration version is. A negative or out-of-range value is a
/// loud store error, never a silent wrap (PLT-09).
pub(crate) fn pragma_version(conn: &Connection) -> Result<u32, PortError> {
    let raw: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(db_error)?;
    u32::try_from(raw)
        .map_err(|_| PortError::Store(format!("database schema version {raw} is invalid")))
}

/// Whether SQLite refused because another connection holds the lock.
fn sqlite_busy(error: &rusqlite::Error) -> bool {
    matches!(
        error,
        rusqlite::Error::SqliteFailure(failure, _)
            if failure.code == rusqlite::ErrorCode::DatabaseBusy
                || failure.code == rusqlite::ErrorCode::DatabaseLocked
    )
}

fn db_io_error(e: std::io::Error) -> PortError {
    PortError::Store(format!("io: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_db(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sb-store-db-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir.join(DATABASE_FILE_NAME)
    }

    #[test]
    fn migrations_are_numbered_contiguously_from_one() {
        for (index, migration) in MIGRATIONS.iter().enumerate() {
            assert_eq!(migration.version, index as u32 + 1);
            assert!(!migration.sql.trim().is_empty());
        }
    }

    #[test]
    fn sqlite_busy_covers_the_busy_and_locked_error_codes() {
        let busy = rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(5),
            Some("database is locked".into()),
        );
        let locked = rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(6),
            Some("database table is locked".into()),
        );
        let other = rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(1),
            Some("no such table".into()),
        );
        assert!(
            sqlite_busy(&busy),
            "SQLITE_BUSY (5) is what a lock held past busy_timeout reports: the retry catches it"
        );
        assert!(sqlite_busy(&locked), "SQLITE_LOCKED (6) is retried too");
        assert!(!sqlite_busy(&other), "any other code is a real store error");
    }

    #[test]
    fn a_lock_held_past_the_migration_wait_fails_with_database_is_locked() {
        let path = scratch_db("migrate-timeout");
        let holder = Connection::open(&path).unwrap();
        holder.execute_batch("BEGIN IMMEDIATE;").unwrap();
        let waiter = Connection::open(&path).unwrap();

        let started = std::time::Instant::now();
        let error = match begin_immediate(&waiter, Duration::from_millis(80), &|_| {}) {
            Ok(_) => panic!("the begin fails after the wait"),
            Err(error) => error,
        };
        let waited = started.elapsed();

        assert!(
            matches!(error, PortError::Store(ref message) if message.contains("locked")),
            "the refusal names the lock: {error:?}"
        );
        assert!(
            waited >= Duration::from_millis(80),
            "the begin retried for the whole wait, took {waited:?}"
        );
        drop(waiter);
        let _ = holder.execute_batch("ROLLBACK;");
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_fresh_database_uses_wal_and_synchronous_full() {
        let path = scratch_db("pragmas");
        let store = SqliteStore::open(&path).unwrap();
        let mode: String = store
            .conn()
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .unwrap();
        assert_eq!(mode.to_ascii_lowercase(), "wal");
        // SQLite reports `synchronous=FULL` as 2 (OFF=0, NORMAL=1, FULL=2).
        let sync: i64 = store
            .conn()
            .query_row("PRAGMA synchronous", [], |row| row.get(0))
            .unwrap();
        assert_eq!(sync, 2, "NFR-32/NFR-33: synchronous must be FULL");
        drop(store);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    /// BE-69, PLT-09: the pre-migration byte copy is made **before any SQL of
    /// the migration runs**. The test stands inside the open migration
    /// transaction — the runner's probe — and sees the backup file already in
    /// place while the database still records the old version and migration
    /// 28's table does not exist yet.
    #[test]
    fn the_pre_migration_copy_exists_while_the_migration_transaction_is_open() {
        let path = scratch_db("copy-before-sql");
        drop(SqliteStore::open(&path).expect("the store opens"));
        // Rewind to the schema before migration 28: that one has not run yet.
        {
            let raw = Connection::open(&path).unwrap();
            raw.execute_batch(
                "DROP TRIGGER ride_headers_import_provenance_insert; ALTER TABLE ride_headers DROP COLUMN import_source; ALTER TABLE ride_headers DROP COLUMN import_activity_id; ALTER TABLE ride_headers DROP COLUMN import_format; DROP TABLE import_audit; DROP TABLE import_state; DROP TABLE sync_athlete_value_proposals; DROP TABLE sync_athlete_values; DROP TABLE cluster_replication_cursors; DROP TABLE cluster_replication_tombstones; DROP TABLE cluster_replication_meta; DROP TABLE cluster_session_permits; DROP TABLE cluster_session_members; DROP TABLE cluster_session_meta; DROP TABLE cluster_link_state; DROP TABLE cluster_peers; DROP TABLE cluster_self; DROP TABLE schema_history; DROP TABLE setup_state; DROP TABLE sync_field_mapping; PRAGMA user_version = 27;",
            )
            .unwrap();
        }
        let backups = path.parent().unwrap().join(crate::schema::BACKUPS_DIR_NAME);
        assert!(!backups.exists(), "no backup exists before the run");

        let store = SqliteStore::connect(&path).expect("the connection opens");
        let seen = std::cell::RefCell::new(Vec::new());
        let probe = |version: u32| {
            let files: Vec<String> = fs::read_dir(&backups)
                .expect("the backup folder exists inside the migration transaction")
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|name| name.ends_with(".db"))
                .collect();
            let recorded: i64 = store
                .conn()
                .query_row("PRAGMA user_version", [], |row| row.get(0))
                .unwrap();
            let tables: i64 = store
                .conn()
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master \
                     WHERE type = 'table' AND name = 'schema_history'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            seen.borrow_mut().push((version, files, recorded, tables));
        };
        store
            .migrate(Some(&probe))
            .expect("the run migrates the rewind forward");

        let seen = seen.into_inner();
        assert_eq!(
            seen.len(),
            14,
            "the fourteen pending migrations (28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41) ran"
        );
        let (version, files, recorded, tables) = &seen[0];
        assert_eq!(*version, 28);
        assert_eq!(
            *recorded, 27,
            "the migration's own user_version write has not happened yet"
        );
        assert_eq!(*tables, 0, "migration 28's SQL has not run yet");
        assert_eq!(files.len(), 1, "the backup file is in place: {files:?}");
        assert!(
            files[0].starts_with("statsbiker-v27-") && files[0].ends_with(".db"),
            "named for the version the run started from: {files:?}"
        );
        // The second pending migration (29, `setup_state`, BE-79) runs after
        // 28 committed: one backup for the whole run, none taken again.
        let (version, files, recorded, tables) = &seen[1];
        assert_eq!(*version, 29);
        assert_eq!(*recorded, 28, "migration 28 committed before 29 runs");
        assert_eq!(*tables, 1, "migration 28's table exists when 29 runs");
        assert_eq!(files.len(), 1, "the run takes one backup: {files:?}");
        // The third pending migration (30, the widened destination CHECK,
        // BE-80) runs after 29 committed: still the one backup of the run.
        let (version, files, recorded, tables) = &seen[2];
        assert_eq!(*version, 30);
        assert_eq!(*recorded, 29, "migration 29 committed before 30 runs");
        assert_eq!(*tables, 1, "migration 28's table exists when 30 runs");
        assert_eq!(files.len(), 1, "the run takes one backup: {files:?}");
        // The fourth pending migration (31, `sync_field_mapping`, BE-81)
        // runs after 30 committed: still the one backup of the run.
        let (version, files, recorded, tables) = &seen[3];
        assert_eq!(*version, 31);
        assert_eq!(*recorded, 30, "migration 30 committed before 31 runs");
        assert_eq!(*tables, 1, "migration 28's table exists when 31 runs");
        assert_eq!(files.len(), 1, "the run takes one backup: {files:?}");
        // The fifth pending migration (32, the import provenance on
        // `ride_headers`, BE-82) runs after 31 committed: still the one
        // backup of the run.
        let (version, files, recorded, tables) = &seen[4];
        assert_eq!(*version, 32);
        assert_eq!(*recorded, 31, "migration 31 committed before 32 runs");
        assert_eq!(*tables, 1, "migration 28's table exists when 32 runs");
        assert_eq!(files.len(), 1, "the run takes one backup: {files:?}");
        // The sixth pending migration (33, the Garmin import — the widened
        // destination CHECKs, `import_audit` and `import_state`, BE-83) runs
        // after 32 committed: still the one backup of the run.
        let (version, files, recorded, tables) = &seen[5];
        assert_eq!(*version, 33);
        assert_eq!(*recorded, 32, "migration 32 committed before 33 runs");
        assert_eq!(*tables, 1, "migration 28's table exists when 33 runs");
        assert_eq!(files.len(), 1, "the run takes one backup: {files:?}");
        // The seventh pending migration (34, the athlete-value sync —
        // `sync_athlete_values` and `sync_athlete_value_proposals`, BE-84)
        // runs after 33 committed: still the one backup of the run.
        let (version, files, recorded, tables) = &seen[6];
        assert_eq!(*version, 34);
        assert_eq!(*recorded, 33, "migration 33 committed before 34 runs");
        assert_eq!(*tables, 1, "migration 28's table exists when 34 runs");
        assert_eq!(files.len(), 1, "the run takes one backup: {files:?}");
        // The eighth pending migration (35, the device-local cluster identity
        // and trust — `cluster_self` and `cluster_peers`) runs after 34
        // committed: still the one backup of the run.
        let (version, files, recorded, tables) = &seen[7];
        assert_eq!(*version, 35);
        assert_eq!(*recorded, 34, "migration 34 committed before 35 runs");
        assert_eq!(*tables, 1, "migration 28's table exists when 35 runs");
        assert_eq!(files.len(), 1, "the run takes one backup: {files:?}");
        // The ninth pending migration (36, the four cluster-replication
        // tables) runs after 35 committed: still the one backup of the run.
        let (version, files, recorded, tables) = &seen[8];
        assert_eq!(*version, 36);
        assert_eq!(*recorded, 35, "migration 35 committed before 36 runs");
        assert_eq!(*tables, 1, "migration 28's table exists when 36 runs");
        assert_eq!(files.len(), 1, "the run takes one backup: {files:?}");
        // The tenth pending migration (37, the tombstone-free discard of a
        // never-finalised ride, SYNC-18) runs after 36 committed: still the
        // one backup of the run.
        let (version, files, recorded, tables) = &seen[9];
        assert_eq!(*version, 37);
        assert_eq!(*recorded, 36, "migration 36 committed before 37 runs");
        assert_eq!(*tables, 1, "migration 28's table exists when 37 runs");
        assert_eq!(files.len(), 1, "the run takes one backup: {files:?}");
        // The eleventh pending migration (38, the cluster link state —
        // `cluster_link_state` and the two new entity kinds) runs after 37
        // committed: still the one backup of the run.
        let (version, files, recorded, tables) = &seen[10];
        assert_eq!(*version, 38);
        assert_eq!(*recorded, 37, "migration 37 committed before 38 runs");
        assert_eq!(*tables, 1, "migration 28's table exists when 38 runs");
        assert_eq!(files.len(), 1, "the run takes one backup: {files:?}");
        // The twelfth pending migration (39, the dropped replaced-value table,
        // plan §10.12) runs after 38 committed: still the one backup of the run.
        let (version, files, recorded, tables) = &seen[11];
        assert_eq!(*version, 39);
        assert_eq!(*recorded, 38, "migration 38 committed before 39 runs");
        assert_eq!(*tables, 1, "migration 28's table exists when 39 runs");
        assert_eq!(files.len(), 1, "the run takes one backup: {files:?}");
        // The thirteenth pending migration (40, the cluster-session restart
        // cache — the three session tables, CS-03) runs after 39 committed:
        // still the one backup of the run.
        let (version, files, recorded, tables) = &seen[12];
        assert_eq!(*version, 40);
        assert_eq!(*recorded, 39, "migration 39 committed before 40 runs");
        assert_eq!(*tables, 1, "migration 28's table exists when 40 runs");
        assert_eq!(files.len(), 1, "the run takes one backup: {files:?}");
        drop(store);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    /// Issue 518 / #282 R1: a store write transaction begins with
    /// `BEGIN IMMEDIATE` — the write lock is held before its first write, so
    /// the session lane and the sync engine (two connections to the one file)
    /// wait for each other through `busy_timeout` instead of a read-then-write
    /// transaction failing at once with `database is locked`
    /// (`SQLITE_BUSY_SNAPSHOT`).
    #[test]
    fn a_write_transaction_holds_the_write_lock_before_its_first_write() {
        let path = scratch_db("write-tx-immediate");
        let mut store = SqliteStore::open(&path).expect("the store opens");
        let other = Connection::open(&path).expect("the second connection opens");
        other
            .busy_timeout(Duration::from_millis(80))
            .expect("the short wait sets");
        let (begun_tx, begun_rx) = std::sync::mpsc::channel();
        let holder = std::thread::spawn(move || {
            let tx = store.write_tx().expect("the write transaction begins");
            begun_tx.send(()).expect("the begin is signalled");
            std::thread::sleep(Duration::from_millis(250));
            tx.execute_batch("CREATE TABLE write_tx_probe (v INTEGER);")
                .expect("the write runs inside the transaction");
            tx.commit().expect("the transaction commits");
        });
        begun_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("the write transaction began");
        assert!(
            other.execute_batch("BEGIN IMMEDIATE;").is_err(),
            "write_tx holds the write lock before its first write"
        );
        holder.join().expect("the holder thread finishes");
        let _ = other.execute_batch("ROLLBACK;");
        drop(other);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
