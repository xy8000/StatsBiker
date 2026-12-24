//! The schema version, the pre-migration backup, the journal and the
//! rollback (BE-69, PLT-09, NFR-24, D-V4-13).
//!
//! The runner in [`db`](crate::db) holds the schema version in
//! `PRAGMA user_version` and applies the numbered migrations at open. This
//! module owns the two halves PLT-09 adds around it:
//!
//! * **the pre-migration backup** — before the first pending migration of a
//!   **non-fresh** store (`user_version > 0`; a fresh store at version 0 takes
//!   none) the runner takes a byte copy of the database into
//!   `<data-dir>/backups/statsbiker-v<version>-<YYYYMMDD-HHMMSS>.db`. The copy
//!   is SQLite's online backup (`sqlite3_backup_*`): every page of the
//!   database as a second connection sees it, **including the frames a crash
//!   left in `statsbiker.db-wal`** — a plain `fs::copy` of the main file alone
//!   would silently drop them, and the crashed store is exactly the one with
//!   the unfinished ride. It is written to a temp file in the backup folder,
//!   synced, renamed into place and the folder synced. The backup is taken
//!   under the migration's `IMMEDIATE` write lock, so no other instance can
//!   migrate between the version read and the copy (D-V4-13, #282);
//! * **the rollback** — [`SchemaPort::rollback_pre_migration`] puts the newest
//!   backup back over the database file (a temp copy beside it, synced and
//!   renamed over it; the stale `-wal`/`-shm` side files of the newer schema
//!   removed) and reopens the connection on the restored version without
//!   migrating. No backup is a loud, permanent refusal naming the reason.
//!
//! The procedure is written down in `docs/architecture/migrations.md`.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::backup::Backup;
use rusqlite::{Connection, OpenFlags, params};
use sb_ports::{BackupInfo, PortError, SchemaMigration, SchemaPort, SchemaStatus};

use crate::db::{SqliteStore, db_error, pragma_version};

/// The folder under the data directory that holds the pre-migration backups
/// (D-V4-13): `<data-dir>/backups/`.
pub const BACKUPS_DIR_NAME: &str = "backups";

/// The name of one backup file: `statsbiker-v<version>-<YYYYMMDD-HHMMSS>.db`.
const BACKUP_PREFIX: &str = "statsbiker-v";
const BACKUP_SUFFIX: &str = ".db";

/// How many pages one backup step copies at a time (the online-backup API's
/// `pages_per_step`; small databases finish in the first step).
const PAGES_PER_STEP: i32 = 1_024;

/// Distinguishes the temp files one process writes inside a folder.
static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

/// The epoch-millisecond instant the migration run stamps its backup file name
/// and records in `schema_history.migrated_at_ms`. The adapter reads the wall
/// clock; nothing above it does.
pub(crate) fn now_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as i64)
}

/// Take the byte copy of the database before the first pending migration of a
/// non-fresh store (PLT-09, D-V4-13, BE-69).
///
/// Called from inside the run's first `IMMEDIATE` write transaction, before
/// any migration SQL runs: the lock is held, so `version` is the schema
/// version of the committed database the copy reads. Answers the backup's file
/// name — the journal's `backup_file` value — and a failure is a loud
/// [`PortError::Store`] that leaves the store unmigrated (the transaction
/// rolls back).
pub(crate) fn take_pre_migration_backup(
    db_path: &Path,
    version: u32,
    epoch_ms: i64,
) -> Result<String, PortError> {
    let folder = backups_dir(db_path);
    fs::create_dir_all(&folder).map_err(io_failed("could not create the backup folder"))?;
    let name = backup_file_name(version, epoch_ms);
    let temp = folder.join(temp_name("backup"));
    write_atomically(&temp, &folder.join(&name), |dest| copy_pages(db_path, dest))?;
    Ok(name)
}

impl SchemaPort for SqliteStore {
    fn schema_status(&self) -> Result<SchemaStatus, PortError> {
        Ok(SchemaStatus {
            version: pragma_version(self.conn())?,
            history: schema_history_rows(self.conn())?,
            backup: newest_backup(self.path())?,
        })
    }

    fn rollback_pre_migration(&mut self) -> Result<(), PortError> {
        let Some(backup) = newest_backup(self.path())? else {
            return Err(PortError::Store(
                "rollback refused: no pre-migration backup exists".to_owned(),
            ));
        };
        let backup_path = backups_dir(self.path()).join(&backup.file_name);

        // Close the live connection before the file is replaced under it; the
        // placeholder keeps the field a handle even though no path below may
        // use it again. Dropping the last connection also checkpoints the WAL,
        // so the side files of the newer schema are on their way out already.
        let placeholder = Connection::open_in_memory().map_err(db_error)?;
        let live = std::mem::replace(self.conn_mut(), placeholder);
        drop(live);
        let restored = restore_over_database(self.path(), &backup_path);
        // Reopen in either case: the restored file after a successful swap,
        // the untouched database when the swap failed. The restored version is
        // read from the file itself — the store keeps it open, it does not
        // migrate it forward again.
        let reopened = self.reopen_without_migrating();
        restored.and(reopened)
    }
}

/// The file name of the pre-migration backup of a store at `version`, taken
/// at `epoch_ms`: `statsbiker-v<version>-<YYYYMMDD-HHMMSS>.db` (D-V4-13).
fn backup_file_name(version: u32, epoch_ms: i64) -> String {
    format!(
        "{BACKUP_PREFIX}{version}-{}{BACKUP_SUFFIX}",
        backup_stamp(epoch_ms)
    )
}

/// The UTC `YYYYMMDD-HHMMSS` stamp of a backup file name, built from the
/// domain's one calendar definition (`format_utc_stamp`, BE-65): the store
/// adapter holds no calendar arithmetic of its own.
fn backup_stamp(epoch_ms: i64) -> String {
    let utc = sb_domain::format_utc_stamp(epoch_ms);
    let digits: String = utc.chars().filter(char::is_ascii_digit).collect();
    format!("{}-{}", &digits[..8], &digits[8..])
}

/// `<data-dir>/backups` for the database file `<data-dir>/statsbiker.db`.
fn backups_dir(db_path: &Path) -> PathBuf {
    data_dir_of(db_path).join(BACKUPS_DIR_NAME)
}

/// The directory the database file lives in; empty for a bare relative file
/// name, so joining still yields the right path.
fn data_dir_of(db_path: &Path) -> &Path {
    db_path.parent().unwrap_or(Path::new(""))
}

/// A temp file name inside the destination's own directory — the atomic
/// write's rule (temp beside the target, then renamed over it, Q32 = c).
fn temp_name(kind: &str) -> String {
    format!(
        ".statsbiker-{kind}-{}-{}.tmp",
        std::process::id(),
        NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
    )
}

/// An I/O failure of the backup or the rollback: permanent and loud, naming
/// what could not be done.
fn io_failed(what: &'static str) -> impl FnOnce(std::io::Error) -> PortError {
    move |error| PortError::Store(format!("pre-migration backup: {what}: {error}"))
}

/// A SQLite failure on the backup side: permanent and loud.
fn sqlite_failed(what: &'static str) -> impl FnOnce(rusqlite::Error) -> PortError {
    move |error| PortError::Store(format!("pre-migration backup: {what}: {error}"))
}

/// Write a file atomically beside its target: `write` fills the temp file,
/// which is synced and then renamed over `target`, and the folder is synced
/// (NFR-24: the bytes are durable before the name points at them). Any
/// failure removes the temp file and leaves the target as it was.
fn write_atomically(
    temp: &Path,
    target: &Path,
    write: impl FnOnce(&Path) -> Result<(), PortError>,
) -> Result<(), PortError> {
    let outcome = write(temp).and_then(|()| sync_file(temp)).and_then(|()| {
        fs::rename(temp, target).map_err(io_failed("could not rename the temp file into place"))
    });
    if let Err(error) = outcome {
        let _ = fs::remove_file(temp);
        return Err(error);
    }
    sync_dir(data_dir_of(target))
}

/// Flush one file's contents to the device.
fn sync_file(path: &Path) -> Result<(), PortError> {
    let file = fs::OpenOptions::new()
        .write(true)
        .open(path)
        .map_err(io_failed("could not open the file to sync it"))?;
    file.sync_all()
        .map_err(io_failed("could not sync the file"))
}

/// Flush a directory entry (the rename) to the device. A directory cannot be
/// opened as a file on Windows; `MoveFileEx` already orders the rename there.
#[cfg(unix)]
fn sync_dir(dir: &Path) -> Result<(), PortError> {
    fs::File::open(dir)
        .map_err(io_failed("could not open the folder to sync it"))?
        .sync_all()
        .map_err(io_failed("could not sync the folder"))
}

#[cfg(not(unix))]
fn sync_dir(_dir: &Path) -> Result<(), PortError> {
    Ok(())
}

/// Copy every page of the database at `db_path` into the new file at `dest`
/// with SQLite's online backup: one consistent copy of the whole database,
/// the write-ahead log of a crashed session included.
fn copy_pages(db_path: &Path, dest: &Path) -> Result<(), PortError> {
    let source = Connection::open(db_path).map_err(sqlite_failed("could not open the database"))?;
    let mut target = Connection::open(dest).map_err(sqlite_failed("could not create the copy"))?;
    let backup =
        Backup::new(&source, &mut target).map_err(sqlite_failed("could not start the copy"))?;
    backup
        .run_to_completion(PAGES_PER_STEP, Duration::from_millis(1), None)
        .map_err(sqlite_failed("could not copy the database"))?;
    Ok(())
}

/// Put the backup back over the database (D-V4-13): the backup's bytes go to a
/// temp file beside the database, are synced and renamed over
/// `statsbiker.db`; the stale `-wal` and `-shm` side files of the newer schema
/// are removed first so SQLite cannot replay its pages over the restored
/// file. The backup file itself stays where it is.
fn restore_over_database(db_path: &Path, backup_path: &Path) -> Result<(), PortError> {
    for suffix in ["-wal", "-shm"] {
        remove_side_file(db_path, suffix)?;
    }
    let temp = data_dir_of(db_path).join(temp_name("restore"));
    write_atomically(&temp, db_path, |dest| {
        fs::copy(backup_path, dest)
            .map(|_| ())
            .map_err(io_failed("could not copy the backup file"))
    })
}

/// Remove one SQLite side file (`-wal`, `-shm`) of the database; a missing one
/// is nothing to do.
fn remove_side_file(db_path: &Path, suffix: &str) -> Result<(), PortError> {
    let mut side: OsString = db_path.as_os_str().to_owned();
    side.push(suffix);
    match fs::remove_file(PathBuf::from(side)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(io_failed("could not remove the stale journal file")(error)),
    }
}

/// The migration runs the store recorded, oldest first. `schema_history`
/// exists from migration 28 on: a store restored from an older backup has no
/// table and no recorded run.
fn schema_history_rows(conn: &Connection) -> Result<Vec<SchemaMigration>, PortError> {
    if !table_exists(conn, "schema_history")? {
        return Ok(Vec::new());
    }
    let mut statement = conn
        .prepare(
            "SELECT from_version, to_version, migrated_at_ms, backup_file \
             FROM schema_history ORDER BY id",
        )
        .map_err(db_error)?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })
        .map_err(db_error)?;
    let mut history = Vec::new();
    for row in rows {
        let (from_version, to_version, migrated_at_ms, backup_file) = row.map_err(db_error)?;
        history.push(SchemaMigration {
            from_version: version_column("from_version", from_version)?,
            to_version: version_column("to_version", to_version)?,
            migrated_at_ms,
            backup_file,
        });
    }
    Ok(history)
}

/// One version column of `schema_history` as a `u32`: a value no schema
/// version can be is a loud store error, never a silent wrap (PLT-09).
fn version_column(column: &str, value: i64) -> Result<u32, PortError> {
    u32::try_from(value)
        .map_err(|_| PortError::Store(format!("schema_history.{column} {value} is invalid")))
}

/// The newest pre-migration backup under `<data-dir>/backups/`, or `None` when
/// the folder holds none (a fresh store, a store that never migrated). Newest
/// is the greatest `YYYYMMDD-HHMMSS` stamp of the file name, the version then
/// deciding a tie; any other file in the folder — a temp file, a hand-made
/// copy — is not a backup this store wrote and is ignored.
fn newest_backup(db_path: &Path) -> Result<Option<BackupInfo>, PortError> {
    let folder = backups_dir(db_path);
    let entries = match fs::read_dir(&folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(io_failed("could not read the backup folder")(error)),
    };
    let mut newest: Option<(String, u32, String)> = None;
    for entry in entries {
        let entry = entry.map_err(io_failed("could not read the backup folder"))?;
        let file_name = entry.file_name();
        let Some(file_name) = file_name.to_str() else {
            continue;
        };
        let Some((version, stamp)) = parse_backup_name(file_name) else {
            continue;
        };
        let key = (stamp.to_owned(), version, file_name.to_owned());
        if newest.as_ref().is_none_or(|current| key > *current) {
            newest = Some(key);
        }
    }
    let Some((_, _, file_name)) = newest else {
        return Ok(None);
    };
    let info = read_backup(&folder.join(&file_name), file_name)?;
    Ok(Some(info))
}

/// `statsbiker-v<version>-<YYYYMMDD>-<HHMMSS>.db` → `(version, "YYYYMMDD-HHMMSS")`.
fn parse_backup_name(name: &str) -> Option<(u32, &str)> {
    let rest = name
        .strip_prefix(BACKUP_PREFIX)?
        .strip_suffix(BACKUP_SUFFIX)?;
    let (version, stamp) = rest.split_once('-')?;
    let (date, time) = stamp.split_once('-')?;
    let version_is_digits = !version.is_empty() && version.bytes().all(|b| b.is_ascii_digit());
    let stamp_is_a_date = date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit());
    let stamp_is_a_time = time.len() == 6 && time.bytes().all(|b| b.is_ascii_digit());
    if !version_is_digits || !stamp_is_a_date || !stamp_is_a_time {
        return None;
    }
    Some((version.parse().ok()?, stamp))
}

/// Read a backup file: the schema version it holds, its size and how many
/// rides it carries. A file that is not a readable database is a loud store
/// error naming the file — the rollback must never swap a broken copy over a
/// working store.
fn read_backup(path: &Path, file_name: String) -> Result<BackupInfo, PortError> {
    let byte_count = fs::metadata(path)
        .map_err(io_failed("could not read the backup file"))?
        .len();
    let (version, rides) =
        read_backup_facts(path).map_err(|error| backup_unreadable(&file_name, error))?;
    Ok(BackupInfo {
        file_name,
        version,
        byte_count,
        rides,
    })
}

/// The facts a backup file answers: its schema version and its ride count.
fn read_backup_facts(path: &Path) -> Result<(u32, u32), PortError> {
    let conn =
        Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(db_error)?;
    let version = pragma_version(&conn)?;
    Ok((version, ride_count(&conn)?))
}

/// A backup that cannot be read as a database of its own: permanent and loud,
/// naming the file.
fn backup_unreadable(file_name: &str, error: PortError) -> PortError {
    PortError::Store(format!(
        "pre-migration backup {file_name} is unreadable: {error}"
    ))
}

/// How many rides a backup holds: its stored ride records without the rides a
/// tombstone deleted (the count the store's history would list of them). A
/// schema older than the ride tables (migration 2) holds none.
fn ride_count(conn: &Connection) -> Result<u32, PortError> {
    if !table_exists(conn, "ride_headers")? {
        return Ok(0);
    }
    let sql = if table_exists(conn, "ride_deletions")? {
        "SELECT COUNT(*) FROM ride_headers \
         WHERE ride_id NOT IN (SELECT ride_id FROM ride_deletions)"
    } else {
        "SELECT COUNT(*) FROM ride_headers"
    };
    let count: i64 = conn
        .query_row(sql, [], |row| row.get(0))
        .map_err(db_error)?;
    Ok(count.clamp(0, i64::from(u32::MAX)) as u32)
}

/// Whether the open database has a table of that name.
fn table_exists(conn: &Connection, table: &str) -> Result<bool, PortError> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            params![table],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    Ok(count > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `YYYYMMDD-HHMMSS` in UTC: `2026-12-24T20:59:59Z` → `20261224-205959`.
    #[test]
    fn a_backup_name_carries_the_version_and_a_utc_stamp() {
        let epoch_ms = 1_798_145_999_000;
        assert_eq!(backup_stamp(epoch_ms), "20261224-205959");
        assert_eq!(
            backup_file_name(27, epoch_ms),
            "statsbiker-v27-20261224-205959.db"
        );
    }

    /// Only a file this store wrote is a backup; anything else in the folder —
    /// a temp file, a hand-made copy — is ignored.
    #[test]
    fn only_backup_file_names_are_parsed() {
        assert_eq!(
            parse_backup_name("statsbiker-v27-20261224-205959.db"),
            Some((27, "20261224-205959"))
        );
        assert_eq!(
            parse_backup_name("statsbiker-v27-20261224-205959.db.tmp"),
            None
        );
        assert_eq!(parse_backup_name(".statsbiker-backup-1-0.tmp"), None);
        assert_eq!(parse_backup_name("statsbiker-v-20261224-205959.db"), None);
        assert_eq!(
            parse_backup_name("statsbiker-vv27-20261224-205959.db"),
            None
        );
        assert_eq!(parse_backup_name("statsbiker-v27-2026122-205959.db"), None);
        assert_eq!(parse_backup_name("statsbiker-v27-20261224-20595.db"), None);
        assert_eq!(parse_backup_name("statsbiker-v27-20261224-20595x.db"), None);
        assert_eq!(parse_backup_name("other-v27-20261224-205959.db"), None);
    }

    /// The atomic write: a failed write removes the temp file and leaves the
    /// target as it was; a failed rename does too.
    #[test]
    fn a_failed_atomic_write_leaves_no_temp_file_and_no_changed_target() {
        let dir = std::env::temp_dir().join(format!("sb-backup-atomic-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join("statsbiker.db");
        fs::write(&target, b"the old bytes").unwrap();

        // The write itself fails: the temp file goes, the target stays.
        let temp = dir.join(temp_name("backup"));
        let failed = write_atomically(&temp, &target, |_| {
            Err(PortError::Store("disk full".to_owned()))
        });
        assert!(failed.is_err(), "the failure is handed back");
        assert!(!temp.exists(), "no temp file survives a failed write");
        assert_eq!(fs::read(&target).unwrap(), b"the old bytes");

        // The rename fails (the target is a directory): the temp file goes too.
        let blocked = dir.join("blocked.db");
        fs::create_dir_all(&blocked).unwrap();
        let temp = dir.join(temp_name("restore"));
        let failed = write_atomically(&temp, &blocked, |dest| {
            fs::write(dest, b"new bytes").map_err(io_failed("could not write the copy"))
        });
        assert!(failed.is_err(), "the failed rename is loud");
        assert!(!temp.exists(), "no temp file survives a failed rename");

        // A write that succeeds lands the bytes under the target's name.
        let placed = dir.join("placed.db");
        write_atomically(&temp, &placed, |dest| {
            fs::write(dest, b"new bytes").map_err(io_failed("could not write the copy"))
        })
        .unwrap();
        assert_eq!(fs::read(&placed).unwrap(), b"new bytes");
        assert!(!temp.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    /// A backup of a schema without the ride tables holds no rides; one with
    /// them counts its stored rides, and a tombstone takes its ride out again
    /// (the `ride_deletions` table appears with migration 18, so a backup of a
    /// schema without it counts every header row).
    #[test]
    fn a_backup_counts_its_stored_rides_and_leaves_a_tombstoned_one_out() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE settings (ftp_w INTEGER NOT NULL) STRICT;")
            .unwrap();
        assert_eq!(ride_count(&conn).unwrap(), 0);
        // No `sqlite_master` entry is a table of that name either.
        assert!(!table_exists(&conn, "ride_headers").unwrap());
        assert!(table_exists(&conn, "settings").unwrap());

        // A schema with the ride headers and no tombstone table yet (before
        // migration 18): every header row is a ride.
        conn.execute_batch(
            "CREATE TABLE ride_headers (ride_id TEXT PRIMARY KEY) STRICT;
             INSERT INTO ride_headers (ride_id) VALUES ('ride-a'), ('ride-b');",
        )
        .unwrap();
        assert_eq!(ride_count(&conn).unwrap(), 2);

        // With the tombstone table the deleted ride is not a ride of the copy.
        conn.execute_batch(
            "CREATE TABLE ride_deletions (ride_id TEXT PRIMARY KEY) STRICT;
             INSERT INTO ride_deletions (ride_id) VALUES ('ride-b');",
        )
        .unwrap();
        assert_eq!(ride_count(&conn).unwrap(), 1);
    }

    /// A clock before the epoch saturates at the epoch's stamp instead of
    /// wrapping the arithmetic.
    #[test]
    fn a_pre_epoch_instant_stamps_as_the_epoch() {
        let stamp = backup_stamp(-1);
        assert_eq!(stamp.len(), 15, "YYYYMMDD-HHMMSS: {stamp}");
        assert_eq!(stamp.as_bytes()[8], b'-');
    }
}
