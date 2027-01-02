# StatsBiker — the store's schema version, its pre-migration backup and the rollback

**Status:** shipped with v0.4 (BE-69, PLT-09, NFR-24, D-V4-13) · **Date:** 2026-12-24
**Port:** `SchemaPort` in `sb-ports`, implemented by `SqliteStore` in `sb-adapter-store`
**Code:** `crates/sb-ports/src/schema.rs`, `crates/sb-adapter-store/src/db.rs`, `crates/sb-adapter-store/src/schema.rs`, `crates/sb-adapter-store/migrations/`
**Requirement:** PLT-09 — *"Version the stored schema and migrate forward automatically, with a documented rollback and a backup taken before migration."*

The local store is one SQLite database, `<data-dir>/statsbiker.db` (ADR-0007, Q20). This document is the written procedure PLT-09 asks for: how the schema is versioned, how a migration runs, the byte copy taken before it, how a rollback puts that copy back, and what happens when a step fails.

## 1. Versioning: `PRAGMA user_version`

* **The version lives in the file.** `PRAGMA user_version` of `statsbiker.db` holds the schema version — an integer that is `0` on a fresh file and `N` once migration `N` has committed. There is no version table, no sidecar file and no version in `config.yaml`.
* **Migrations are numbered from 1 without gaps.** One `crates/sb-adapter-store/migrations/NNNN_*.sql` file per migration, embedded in the binary with `include_str!` and appended as the next entry of the `MIGRATIONS` array in `db.rs` (a unit test asserts the version equals the array position). The binary carries its own schema and can never run a migration the build did not ship; a shipped migration is never edited — a mistake is a new number.
* **A migration runs at open, in its own transaction.** `SqliteStore::open` reads `user_version` **inside** a `BEGIN IMMEDIATE` write transaction (so a second StatsBiker instance that raced for the same older file waits on the lock and then sees the version the first one committed, #282), applies exactly the next migration (`N+1`), sets `user_version` to it and commits. A database whose `user_version` is **newer** than the newest migration the build carries is refused with a loud, permanent `PortError::Store` — never opened on a guess.
* **The newest number is the build's target.** Migrations 1–27 are the v0.1–v0.3 schema; **migration 28** adds the operational `schema_history` table of §3, **migration 29** adds the operational one-row `setup_state` table (`first_run_done`, BE-79: the first-run flag the setup screen reads, excluded from the full-store document by the operational-row rule) and **migration 30** widens the sync tables' destination CHECK with the `strava` word (BE-80, SYNC-11: every sync table of migrations 20–25 is rebuilt with `destination IN ('intervals', 'strava')`, its rows, indexes and triggers kept); **migration 31** adds the typed `sync_field_mapping` table (BE-81, SYNC-12: the per-destination field mapping — name, description, privacy and sport type, each with its source value and its opt-out, no JSON blob; a missing row reads as the drawn DSN-07 defaults, and the table is the ninth section of the format-2 full-store document, §7.9); **migration 32** adds the provenance of an imported ride to `ride_headers` (BE-82, SYNC-10, DATA-11: the three typed columns `import_source` (`garmin`), `import_activity_id` and `import_format` (`json` | `fit`), all set on an imported ride and all NULL on a ride this app recorded itself, with an insert-only trigger refusing a partly set provenance). **migration 33** adds the Garmin Connect import (BE-83, SYNC-10, DATA-11, DATA-07: the pull-only destination word `garmin` on the two tables every destination has — `sync_switches` and `sync_credentials`, rebuilt like migration 30 did for `strava`, their rows, indexes and triggers kept — plus the append-only `import_audit` log (one row per pulled activity: `activity_id`, its own start, the `ride_id` it became or NULL, `event` `activity`, `outcome` `imported`/`duplicate`/`unparsable`/`failed`, the DATA-07 `detail` rule word and `actor`; both triggers refuse UPDATE and DELETE) and the `import_state` watermark (`destination`, `last_activity_started_at_ms`, `last_run_at_ms`); the queue, per-ride state, conflict and remote-check tables keep `destination IN ('intervals', 'strava')` — a pull-only source uploads nothing — and both new tables are sections of the format-2 full-store document, §7.10 and §7.11). **migration 34** adds the athlete-value sync (BE-84, SYNC-15, NFR-45: the typed `sync_athlete_values` table — one row per destination with the direction column `direction` (`off` default, `download`, `twoWay`), the athlete record's `ftp_w` / `source` (`local` | `intervals`) / `at_ms` and the `pushed_ftp_w` / `pushed_at_ms` pair of the last `twoWay` push — and the typed `sync_athlete_value_proposals` table — the proposal on the table: `ftp_w`, `source` (`intervals` only), `fetched_at_ms`, `current_local_w`, `remote_updated_at_ms` and the `declined` flag; no JSON blob, no column can hold a credential, and both tables are sections of the format-2 full-store document, §7.12 and §7.13). **migration 35** adds the device-local cluster identity and trust (`cluster_self`: the one-row identity of this installation — device id, short id, name, platform, the self-signed certificate and its SHA-256 fingerprint; `cluster_peers`: the trust list of `paired` and `refused` peers, Cluster-Sync-MVP, `0035_cluster_devices.sql`). **migration 36** adds the cluster replication (four tables, `0036_cluster_replication.sql`: `cluster_replication_meta` and `cluster_replication_tombstones` travel in the format-3 full-store document, §7.14; `cluster_replication_cursors` — per peer, with the `cluster_peers` foreign key `ON DELETE CASCADE` so an unpair removes the cursor and stops replication — and `cluster_replication_replaced` stay device-local, `docs/architecture/full-store-export.md` §9.2). **migration 37** (SYNC-18, operator decision 2026-12-29) amends the ride tables' `no_delete` triggers (`0037_ride_discard.sql`): a row of a ride that was **never finalised** (no `ride_finalisations` row) may be deleted without a `ride_deletions` tombstone, which is what `RideLogPort::discard_ride` needs for the short-ride `Discard` — while a finalised ride's rows, its finalisation row included, still abort unless the tombstone exists. The newest number is the build's target; the next free number is the next card's. **migration 38** (CLU-20, CLU-21, SYNC-15, SYNC-16, `docs/planning/cluster-sync-plan.md` §10.4, `0038_cluster_link_state.sql`) widens the entity-kind CHECK of `cluster_replication_meta` and `cluster_replication_tombstones` with the `link` and `upload` kinds (both tables rebuilt the way migration 3 rebuilds a table, rows and the two `local_seq` unique indexes kept) and adds `cluster_link_state` — the one row per destination naming the device that holds its credential (an **unowned** link is a payload with both owner columns NULL, never a tombstone). The new table names a device id and is device-local: it joins the exclusion rule of `docs/architecture/full-store-export.md` §9.2 in the same commit, so a restored copy starts unowned. **migration 39** (2026-12-29 operator decision, `docs/planning/cluster-sync-plan.md` §10.12: no replaced-value message) drops `cluster_replication_replaced` again — a newer scalar applies silently, so the table had no writer and no reader left; the store's schema version moves to 39 and the backup format stays 3. **migration 40** (Cluster-Session plan §4.5, CS-03, `0040_cluster_session.sql`) adds the device-local session restart cache — three STRICT tables: `cluster_session_meta` (the one row `id = 1`: `session_id`, `ride_id`, `self_role`, `session_fence`, `state` `pre`/`running`/`paused`/`finished`, the start and update instants), `cluster_session_members` (the last known roster per session: name, platform, role incl. `display_only`, presence) and `cluster_session_permits` (the last known owner + active on-demand permit rows per peripheral: holder, fence, expiry). The session lives in memory; the rows let a restarting member rejoin as `joining` (Q64 = a). The store's schema version moves to 40 and the backup format stays 3 — all three tables join the exclusion rule of `docs/architecture/full-store-export.md` §9.2 in the same commit. **migration 41** (issue #801, Card 1, `0041_drop_unfinished_ride_meta.sql`) deletes the `cluster_replication_meta` rows of never-finalised rides (`entity_kind = 'ride'` without a `ride_finalisations` row): a ride replicates once, at its finalisation, so an unfinished ride carries no meta row and never travels; the store's schema version moves to 41 and the backup format stays 3.
* **Records are not part of the schema version.** The version covers the SQL schema only; the full-store document has its own `format_version` (`docs/architecture/full-store-export.md`).

## 2. The pre-migration backup (PLT-09, D-V4-13)

**When:** before the first pending migration of a **non-fresh** store — a store whose `user_version` is `> 0` and `< target`. A fresh store (version `0`, no schema yet) takes **no** backup: there is nothing an older build could have written and nothing to roll back to.

**Where:** `<data-dir>/backups/statsbiker-v<version>-<YYYYMMDD-HHMMSS>.db`

* `<version>` is the schema version the run starts from (the `user_version` read under the write lock);
* the stamp is **UTC** (`YYYYMMDD-HHMMSS`, built from the domain's one calendar definition, `sb_domain::format_utc_stamp`), so a backup name sorts chronologically and carries no locale;
* a fresh store writes no backup and no `backups/` folder exists until the first upgrade.

**How — the byte copy:**

* The copy is SQLite's **online backup** (`sqlite3_backup_*`, the `backup` feature of `rusqlite`): every page of the database as a second connection reads it, written into a new database file. That second connection reads the **committed** pre-run state while the migration holds the `IMMEDIATE` write lock — WAL readers do not wait on a writer — so no other instance can migrate between the version read and the copy.
* **Why not `fs::copy` of the main file alone:** the store runs `journal_mode = WAL`. Committed frames a crashed session left in `statsbiker.db-wal` are not in `statsbiker.db`; a plain file copy would silently drop them — and the crashed store is exactly the one carrying an unfinished ride (BE-27). The online backup copies the database *as SQLite sees it*, write-ahead log included, into one standalone file.
* **Atomic:** the copy goes to a temp file in `backups/` (`.statsbiker-backup-<pid>-<n>.tmp`), is `fsync`ed, renamed to its final name, and the folder is `fsync`ed (`NFR-24`: the bytes are durable before the name points at them). A failed copy removes the temp file; any other file in `backups/` that is not named `statsbiker-v<n>-<YYYYMMDD-HHMMSS>.db` is ignored.

## 3. The journal: `schema_history` (migration 28)

One row per **migration run** that changed the schema at open, written in the run's **last** transaction (the one that reaches the target version):

| Column | Type | Meaning |
|---|---|---|
| `id` | `INTEGER PRIMARY KEY AUTOINCREMENT` | the row's own key |
| `from_version` | `INTEGER NOT NULL CHECK (>= 0)` | `user_version` as the run found it — `0` on a fresh store |
| `to_version` | `INTEGER NOT NULL CHECK (> from_version)` | the version the run ended at (the build's newest migration) |
| `migrated_at_ms` | `INTEGER NOT NULL CHECK (>= 0)` | the epoch-millisecond instant the run committed |
| `backup_file` | `TEXT` (nullable) | the pre-migration backup's file name under `<data-dir>/backups/`; `NULL` for a fresh run, which takes none |

* **One row per run, not per step:** a store that opens at version `N` on a build at `N+1` records one row `N → N+1`; a fresh store records one row `0 → 39`. A store from before migration 28 has no `schema_history` table: its history reads as empty.
* The table is `STRICT`, typed (`INTEGER`/`TEXT`, no JSON or blob column), and its `CHECK`s refuse a negative version, a run that goes nowhere and a negative instant.
* **Operational rows, not athlete records:** the full-store document excludes `schema_history` and the backup metadata by rule (`docs/architecture/full-store-export.md` §9.2). A restore into a fresh instance starts with a fresh migration run and carries no old journal or backup along.

## 4. Reading the status — `SchemaPort`

`SchemaPort::schema_status(&self) -> Result<SchemaStatus, PortError>` answers:

* `version` — the version the open database records;
* `history: Vec<SchemaMigration>` — every recorded run, oldest first (`from_version`, `to_version`, `migrated_at_ms`, `backup_file`);
* `backup: Option<BackupInfo>` — the **newest** backup file under `<data-dir>/backups/` (the greatest `YYYYMMDD-HHMMSS` stamp; the version decides a tie), with its `file_name`, the `version` the copy itself holds, its `byte_count` and its ride count (`rides`: its stored ride records, tombstoned rides excluded). `None` when the folder holds no backup.

The read is read-only. It is loud instead of guessing: a corrupt `schema_history` row (a version no schema version can be), a negative `user_version`, an unreadable backup file or an unusable `backups/` folder is a `PortError::Store` naming what is wrong.

## 5. The rollback procedure (PLT-09, D-V4-13)

**One port call:** `SchemaPort::rollback_pre_migration(&mut self) -> Result<(), PortError>` restores the newest backup over the database. What it does, in order:

1. Find the newest backup under `<data-dir>/backups/` and read it (its version, its ride count, its size). A backup that cannot be read as a database is refused **now**, before the live file is touched.
2. **No backup → refused, loudly:** a permanent `PortError::Store` whose message is `rollback refused: no pre-migration backup exists`. A fresh store never migrated and has nothing to roll back to; the screen shows that reason and disables the action — it is never hidden (DSN-08).
3. Close the live connection (the last connection closing checkpoints the WAL).
4. Remove the stale `statsbiker.db-wal` / `statsbiker.db-shm` side files of the newer schema, so SQLite cannot replay the newer pages over the restored file.
5. Copy the backup to a temp file beside the database, `fsync` it, rename it over `statsbiker.db`, `fsync` the data folder — the same atomic-write rule as §2. The backup file itself **stays** where it is: a repeated rollback restores the same store, and the operator keeps the copy.
6. Reopen the connection on the restored file **without** migrating it forward again, and record the restored version as the open store's schema version. The store now reads the old version with every ride of that backup intact.

**What a rollback means for the running app.** The running build is newer than the store it now holds: any read of a table its schema does not carry fails loudly with a `PortError::Store`. The rollback is the undo of an update — the operator closes the app and goes back to the older build (or the older build is reinstalled). **A restart of the newer build migrates the restored store again** (a normal run at `N`, so it takes a fresh backup of the restored store first and records a new `N → N+1` row). The pre-migration backup of the *first* run is still in `backups/` until the operator removes it.

**Doing it by hand (no command needed).** With StatsBiker closed:

1. stop the app (no connection may hold the database);
2. copy `<data-dir>/statsbiker.db` to a safe place if you want to keep the newer state;
3. copy the newest `<data-dir>/backups/statsbiker-v<N>-<YYYYMMDD-HHMMSS>.db` over `<data-dir>/statsbiker.db`;
4. delete `<data-dir>/statsbiker.db-wal` and `<data-dir>/statsbiker.db-shm` if they exist;
5. start the older build (its schema version is `N`). Starting the newer build instead migrates again, as above.

## 6. Failure cases

| What fails | What happens | Where the store stands |
|---|---|---|
| **A migration's SQL or backfill fails** | That migration's transaction rolls back — schema change, backfilled rows and the journal row together. The open fails with a loud `PortError::Store` naming the migration. | `user_version` is the version before the failed step; the backup of the run's start version stays in `backups/` and `rollback_pre_migration` restores it. Earlier steps of the same run (when several were pending) stay committed as a valid schema of their own version. |
| **The backup copy cannot be taken** (folder unusable, disk full, I/O error) | The run stops **before** any migration SQL: loud `PortError::Store`, transaction rolled back, `schema_history` gets no row. The store does not migrate without its copy. | `user_version` unchanged; the temp file is removed. |
| **`user_version` is newer than the build knows** | Refused at open, loud `PortError::Store` ("newer than supported"). No backup is taken; no migration runs. | File untouched. |
| **`user_version` is negative** | Refused at open (and on the status read), loud `PortError::Store`, never wrapped into a version. | File untouched. |
| **No backup exists when the rollback is asked for** | Permanent `PortError::Store`: `rollback refused: no pre-migration backup exists`. | Nothing changed. |
| **The newest backup is corrupt** (not a database) | The status read and the rollback both refuse loudly, naming the file. The rollback never swaps a broken copy over a working store. | The live database is untouched. |
| **A `schema_history` row carries an impossible version** | Loud `PortError::Store` on the status read naming the column and value; nothing is wrapped or defaulted. | The database is untouched (read-only). |
| **Two instances open the same older file at once** | Both enter the migration loop; one takes the write lock first, migrates and commits; the other waits (busy timeout, retried across the migration-run budget, #282), then reads the new version and finds nothing pending. | One migration run, one `schema_history` row, one backup. |
| **The app crashes between the backup and the commit** | The backup file is already durable under its name; the crashed transaction left nothing committed. | Next open runs the migration again and takes a further backup. |

## 7. Tests

* `crates/sb-adapter-store/tests/schema_history.rs` — the fresh store (no backup, one row from 0), the `N → N+1` upgrade with its backup file, the tombstoned ride left out of the backup's ride count, the failing migration that rolls back and leaves the backup, `rollback_pre_migration` restoring the old version with the ride count and the summaries intact and its refusal without a backup, the newest-backup rule, the corrupt backup and the unusable backup folder, the corrupt journal row, the negative `user_version`, and the typed `PRAGMA table_info` columns and `CHECK`s.
* `crates/sb-adapter-store/src/db.rs` (`the_pre_migration_copy_exists_while_the_migration_transaction_is_open`) — the copy is in place **inside** the open migration transaction, before that migration's SQL runs.
* `crates/sb-adapter-store/src/schema.rs` — the backup name stamp, the name parser and the atomic write's failure handling.
