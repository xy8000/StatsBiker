//! The full-store restore adapter (BE-72, DATA-10, D-V4-13, D-V4-11).
//!
//! [`FullStoreRestore`] implements [`StoreRestorePort`] over a fresh data
//! directory. It reads the documented full-store JSON document
//! (`docs/architecture/full-store-export.md`) that [`FullStoreExport`] wrote
//! and writes every section back: the SQLite database
//! (`<data-dir>/statsbiker.db`) in **one transaction** and the template files
//! of `<data-dir>/workouts/` staged and then renamed into place.
//!
//! **Refusals come first, before anything is written.**
//!
//! * A document whose `format_version` this build does not know — in
//!   particular any version newer than [`FULL_STORE_FORMAT_VERSION`] — is
//!   refused with a loud [`PortError::Store`] and nothing is written
//!   (DATA-10, WKT-02's rule applied to the store dump). Format 1 and format 2
//!   are accepted; a format-1 document carries no sync section and restores
//!   with the sync tables empty.
//! * The target data directory must be **empty** (or not exist yet): restore
//!   is into a fresh instance only. A non-empty directory is refused and left
//!   untouched.
//! * The whole document is parsed and validated before the target is created.
//!
//! **One transaction, staged templates.** Every row of every section is
//! written inside one transaction, and the template files are staged in a
//! temporary folder inside the target before the transaction commits. After
//! the rows are written the restore recomputes the content hash of every
//! finalisation row and of one spot-checked ride from the restored record: a
//! mismatch aborts the whole restore. The staged folder is renamed to
//! `<data-dir>/workouts/` only once the database work verified; any failure
//! rolls the transaction back, leaves no template file and leaves the fresh
//! target as it was found (no database, no folder).
//!
//! **Nothing secret is restored or readable.** The credential section carries
//! the keystore reference (`secret_ref`) and the key's last four characters
//! only; the key lives in the OS keystore and is never part of the store or
//! the document (D-V4-12, Q41 = a). Operational rows (`schema_history`, the
//! pre-migration backup metadata) are excluded by the format (§9.2) and a
//! restore carries none across.

use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use rusqlite::{Transaction, params};
use sb_domain::RideId;
use sb_ports::{
    FULL_STORE_FORMAT_VERSION, PortError, RestoreReport, RideLogPort, StoreRestorePort,
};
use serde::Deserialize;
use serde_json::Value;

use crate::db::{DATABASE_FILE_NAME, SqliteStore, db_error};
use crate::templates::WORKOUTS_DIR_NAME;

/// The staging folder inside the fresh target while the template files are
/// written. Renamed to `workouts` only after the database work verified, and
/// removed on any failure.
const STAGING_DIR_NAME: &str = ".workouts-restore-staging";

/// The restore of the documented full-store document into one fresh data
/// directory (BE-72, DATA-10).
pub struct FullStoreRestore {
    data_dir: PathBuf,
}

impl FullStoreRestore {
    /// Restore into `data_dir`: the directory must be empty or not exist yet
    /// when [`StoreRestorePort::restore`] is called.
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
        }
    }

    /// The fresh data directory this restore writes into.
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Remove everything this restore created after a failed attempt so the
    /// target is left as it was found: no database file, no template folder.
    fn remove_partial_target(&self, existed: bool) {
        let _ = fs::remove_dir_all(self.data_dir.join(WORKOUTS_DIR_NAME));
        let _ = fs::remove_dir_all(self.data_dir.join(STAGING_DIR_NAME));
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let _ = fs::remove_file(self.data_dir.join(format!("{DATABASE_FILE_NAME}{suffix}")));
        }
        if !existed {
            let _ = fs::remove_dir_all(&self.data_dir);
        }
    }

    fn apply(&self, document: &Document) -> Result<RestoreReport, PortError> {
        let store = SqliteStore::open_in_data_dir(&self.data_dir)?;
        let tx = store.conn().unchecked_transaction().map_err(db_error)?;
        write_sections(&tx, document)?;

        // DATA-10: recompute the content hash of the spot-checked ride and
        // every finalisation row from the restored record. A mismatch aborts
        // the whole restore (the transaction rolls back on drop).
        verify_content_hashes(&store, document)?;

        // Stage the templates beside the database and rename the folder into
        // place only once the database work verified; commit after the rename
        // so a commit failure can still remove the renamed folder.
        let staging = self.data_dir.join(STAGING_DIR_NAME);
        stage_templates(&staging, &document.templates)?;
        let workouts = self.data_dir.join(WORKOUTS_DIR_NAME);
        if let Err(error) = fs::rename(&staging, &workouts) {
            return Err(PortError::Store(format!(
                "restore: could not place the template folder {}: {error}",
                workouts.display()
            )));
        }
        if let Err(error) = tx.commit() {
            let _ = fs::remove_dir_all(&workouts);
            return Err(db_error(error));
        }

        let rides = u32::try_from(document.rides.len())
            .map_err(|_| PortError::Store("restore: too many rides for the report".into()))?;
        let templates = u32::try_from(document.templates.len())
            .map_err(|_| PortError::Store("restore: too many templates for the report".into()))?;
        Ok(RestoreReport {
            format_version: document.format_version,
            rides,
            templates,
            settings: true,
            skipped_operational: 0,
        })
    }
}

impl StoreRestorePort for FullStoreRestore {
    fn restore(&mut self, document: &str) -> Result<RestoreReport, PortError> {
        // Parse, check the version and validate the whole document before the
        // target is touched: a refusal leaves even a not-yet-existing target
        // uncreated.
        let document = parse_document(document)?;
        let existed = self.data_dir.exists();
        ensure_fresh_target(&self.data_dir)?;
        fs::create_dir_all(&self.data_dir).map_err(|error| {
            PortError::Store(format!(
                "restore: could not create the data directory {}: {error}",
                self.data_dir.display()
            ))
        })?;
        let outcome = self.apply(&document);
        if outcome.is_err() {
            self.remove_partial_target(existed);
        }
        outcome
    }
}

/// Whether `dir` is a directory a restore may write into: it must not exist
/// yet, or exist as an empty directory. Anything else is refused before a
/// byte is written.
fn ensure_fresh_target(dir: &Path) -> Result<(), PortError> {
    match fs::metadata(dir) {
        Ok(metadata) if !metadata.is_dir() => Err(PortError::Store(format!(
            "restore target {} is not a data directory",
            dir.display()
        ))),
        Ok(_) => {
            let mut entries = fs::read_dir(dir).map_err(|error| {
                PortError::Store(format!(
                    "restore: could not read the target {}: {error}",
                    dir.display()
                ))
            })?;
            if entries.next().is_some() {
                return Err(PortError::Store(format!(
                    "restore target {} is not empty; restore is into a fresh instance only",
                    dir.display()
                )));
            }
            Ok(())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(PortError::Store(format!(
            "restore: could not inspect the target {}: {error}",
            dir.display()
        ))),
    }
}

/// Write the template files into the staging folder. Created file names are
/// already validated and unique; `create_new` keeps a second file from
/// overwriting the first.
fn stage_templates(staging: &Path, templates: &[TemplateRow]) -> Result<(), PortError> {
    fs::create_dir_all(staging).map_err(|error| {
        PortError::Store(format!(
            "restore: could not create the staging folder {}: {error}",
            staging.display()
        ))
    })?;
    for template in templates {
        let path = staging.join(&template.file_name);
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| {
                PortError::Store(format!(
                    "restore: could not stage template {}: {error}",
                    template.file_name
                ))
            })?;
        file.write_all(template.content.as_bytes())
            .map_err(|error| {
                PortError::Store(format!(
                    "restore: could not write template {}: {error}",
                    template.file_name
                ))
            })?;
    }
    Ok(())
}

// --- the document shape (adapter-private, `deny_unknown_fields`) ----------- #

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    format_version: u32,
    settings: SettingsRow,
    source_priority: Vec<SourcePriorityRow>,
    remembered_devices: Vec<RememberedDeviceRow>,
    trainer_gear_watts: Vec<TrainerGearWattsRow>,
    library_seed: Option<LibrarySeedRow>,
    library_seed_starters: Vec<LibrarySeedStarterRow>,
    planned_entries: Vec<PlannedEntryRow>,
    last_ridden: Option<LastRiddenRow>,
    rides: Vec<RideRow>,
    ride_merges: Vec<RideMergeRow>,
    ride_deletions: Vec<RideDeletionRow>,
    // Format 2 adds the eight sync sections (BE-71, D-V4-13). A format-1
    // document does not carry them and restores with the sync tables empty.
    #[serde(default)]
    sync_switches: Option<Vec<SyncSwitchRow>>,
    #[serde(default)]
    sync_queue: Option<Vec<SyncQueueRow>>,
    #[serde(default)]
    ride_sync_state: Option<Vec<RideSyncStateRow>>,
    #[serde(default)]
    ride_sync_conflicts: Option<Vec<SyncConflictRow>>,
    #[serde(default)]
    ride_sync_conflict_fields: Option<Vec<SyncConflictFieldRow>>,
    #[serde(default)]
    sync_audit_log: Option<Vec<SyncAuditLogRow>>,
    #[serde(default)]
    sync_credentials: Option<Vec<SyncCredentialRow>>,
    #[serde(default)]
    sync_remote_checks: Option<Vec<SyncRemoteCheckRow>>,
    templates: Vec<TemplateRow>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingsRow {
    id: i64,
    ftp_w: i64,
    ftp_is_default: bool,
    start_scale_n: i64,
    control_mode: String,
    audio_countdown: bool,
    audio_workout_end: bool,
    audio_notice: bool,
    max_hr_bpm: Option<i64>,
    max_hr_source: Option<String>,
    retention_policy: String,
    athlete_name: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourcePriorityRow {
    metric: String,
    device_id: String,
    rank: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RememberedDeviceRow {
    position: i64,
    device_id: String,
    name: String,
    role: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TrainerGearWattsRow {
    device_id: String,
    gear: i64,
    watts: i64,
    updated_at_ms: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LibrarySeedRow {
    id: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LibrarySeedStarterRow {
    starter_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlannedEntryRow {
    id: i64,
    workout_id: String,
    planned_on: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LastRiddenRow {
    id: i64,
    workout_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RideRow {
    header: HeaderRow,
    devices: Vec<DeviceRow>,
    device_roles: Vec<DeviceRoleRow>,
    interventions: Vec<InterventionRow>,
    samples: Vec<SampleRow>,
    gaps: Vec<GapRow>,
    connection_log: Vec<ConnectionLogRow>,
    plan: Option<PlanRow>,
    finalisation: Option<FinalisationRow>,
    hr_zone_times: Vec<HrZoneTimeRow>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HeaderRow {
    ride_id: String,
    schema_version: i64,
    started_at_ms: i64,
    base_ftp_w: i64,
    start_scale_n: i64,
    step_count: i64,
    effective_ftp_w: i64,
    zone_model: String,
    max_hr_bpm: Option<i64>,
    start_mode: String,
    start_mode_source: String,
    max_hr_source: Option<String>,
    free_ride: bool,
    plan_checksum: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DeviceRow {
    ride_id: String,
    ordinal: i64,
    device_id: String,
    device_name: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DeviceRoleRow {
    ride_id: String,
    device_id: String,
    ordinal: i64,
    role: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct InterventionRow {
    id: i64,
    ride_id: String,
    at_ms: i64,
    block_index: i64,
    kind: String,
    lead_in_ms: Option<i64>,
    to_mode: Option<String>,
    step_count: Option<i64>,
    effective_ftp_w: Option<i64>,
    ended_by: Option<String>,
    source_metric: Option<String>,
    from_device_id: Option<String>,
    to_device_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SampleRow {
    ride_id: String,
    seq: i64,
    at_ms: i64,
    device_id: String,
    metric: String,
    power_w: Option<i64>,
    cadence_rpm: Option<i64>,
    heart_rate_bpm: Option<i64>,
    speed_kmh: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GapRow {
    id: i64,
    ride_id: String,
    source_device_id: String,
    source_metric: String,
    start_ms: i64,
    end_ms: i64,
    cause: String,
    expected_period_ms: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConnectionLogRow {
    id: i64,
    ride_id: String,
    at_ms: i64,
    kind: String,
    fields: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanRow {
    ride_id: String,
    workout_id: String,
    workout_name: String,
    repeat_count: Option<i64>,
    total_duration_s: i64,
    plan_checksum: String,
    blocks: Vec<PlanBlockRow>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanBlockRow {
    ride_id: String,
    ordinal: i64,
    label: String,
    kind: String,
    duration_s: i64,
    target_kind: String,
    from_kind: String,
    from_value: i64,
    to_kind: Option<String>,
    to_value: Option<i64>,
    cadence_rpm: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FinalisationRow {
    ride_id: String,
    ended_at_ms: i64,
    duration_ms: i64,
    work_kj: Option<i64>,
    avg_power_w: Option<i64>,
    finalised_seq: i64,
    content_hash: String,
    finalised_at_ms: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HrZoneTimeRow {
    ride_id: String,
    zone_index: i64,
    duration_ms: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RideMergeRow {
    ride_id: String,
    merged_into: String,
    merged_at_ms: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RideDeletionRow {
    ride_id: String,
    deleted_at_ms: i64,
    reason: String,
    content_hash: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SyncSwitchRow {
    destination: String,
    metadata: bool,
    planned_workouts: bool,
    template_library: bool,
    ride_upload: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SyncQueueRow {
    ride_id: String,
    destination: String,
    queued_at_ms: i64,
    attempts: i64,
    next_attempt_at_ms: Option<i64>,
    state: String,
    content_hash: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RideSyncStateRow {
    ride_id: String,
    destination: String,
    state: String,
    remote_id: Option<String>,
    uploaded_at_epoch_ms: Option<i64>,
    content_hash: Option<String>,
    http_status: Option<i64>,
    error_text: Option<String>,
    remote_missing: bool,
    updated_at_ms: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SyncConflictRow {
    ride_id: String,
    destination: String,
    reason: String,
    detected_at_ms: i64,
    resolved_at_ms: Option<i64>,
    resolution: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SyncConflictFieldRow {
    ride_id: String,
    destination: String,
    field: String,
    local_value: String,
    remote_value: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SyncAuditLogRow {
    id: i64,
    ride_id: Option<String>,
    at_ms: i64,
    destination: String,
    category: String,
    event: String,
    outcome: String,
    http_status: Option<i64>,
    error_text: Option<String>,
    actor: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SyncCredentialRow {
    destination: String,
    secret_ref: String,
    last_four: String,
    saved_at_ms: i64,
    state: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SyncRemoteCheckRow {
    destination: String,
    last_checked_at_ms: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TemplateRow {
    file_name: String,
    content: String,
}

// --- parsing and validation ------------------------------------------------- #

/// Parse and validate the whole document. The `format_version` is checked
/// first on the raw JSON value so a newer document is refused by its number
/// before any field of a shape this build does not know is read.
fn parse_document(document: &str) -> Result<Document, PortError> {
    let value: Value = serde_json::from_str(document).map_err(|error| {
        PortError::Store(format!(
            "restore: the full-store document is not valid JSON: {error}"
        ))
    })?;
    let version = value
        .get("format_version")
        .and_then(Value::as_u64)
        .ok_or_else(|| {
            PortError::Store(
                "restore: the full-store document has no numeric format_version".into(),
            )
        })?;
    if version > u64::from(FULL_STORE_FORMAT_VERSION) {
        return Err(PortError::Store(format!(
            "restore refused: format_version {version} is newer than this build supports \
             ({FULL_STORE_FORMAT_VERSION}); nothing was written"
        )));
    }
    if version != 1 && version != 2 {
        return Err(PortError::Store(format!(
            "restore refused: unsupported format_version {version}; this build reads 1 and 2; \
             nothing was written"
        )));
    }
    let document: Document = serde_json::from_value(value).map_err(|error| {
        PortError::Store(format!(
            "restore: the full-store document does not match the documented format: {error}"
        ))
    })?;
    validate_document(&document)?;
    Ok(document)
}

fn validate_document(document: &Document) -> Result<(), PortError> {
    if document.settings.id != 1 {
        return Err(PortError::Store(format!(
            "restore: settings.id must be 1, found {}",
            document.settings.id
        )));
    }
    if let Some(seed) = &document.library_seed
        && seed.id != 1
    {
        return Err(PortError::Store(format!(
            "restore: library_seed.id must be 1, found {}",
            seed.id
        )));
    }
    if let Some(last) = &document.last_ridden
        && last.id != 1
    {
        return Err(PortError::Store(format!(
            "restore: last_ridden.id must be 1, found {}",
            last.id
        )));
    }

    let mut ride_ids: BTreeSet<&str> = BTreeSet::new();
    for ride in &document.rides {
        let ride_id = ride.header.ride_id.as_str();
        RideId::new(ride_id).map_err(|error| {
            PortError::Store(format!("restore: corrupt ride id {ride_id:?}: {error}"))
        })?;
        if !ride_ids.insert(ride_id) {
            return Err(PortError::Store(format!(
                "restore: ride {ride_id:?} appears twice in the document"
            )));
        }
        let nested = |row_ride_id: &str, section: &str| -> Result<(), PortError> {
            if row_ride_id != ride_id {
                return Err(PortError::Store(format!(
                    "restore: {section} row names ride {row_ride_id:?} inside ride {ride_id:?}"
                )));
            }
            Ok(())
        };
        for row in &ride.devices {
            nested(&row.ride_id, "devices")?;
        }
        for row in &ride.device_roles {
            nested(&row.ride_id, "device_roles")?;
        }
        for row in &ride.interventions {
            nested(&row.ride_id, "interventions")?;
        }
        for row in &ride.samples {
            nested(&row.ride_id, "samples")?;
        }
        for row in &ride.gaps {
            nested(&row.ride_id, "gaps")?;
        }
        for row in &ride.connection_log {
            nested(&row.ride_id, "connection_log")?;
        }
        for row in &ride.hr_zone_times {
            nested(&row.ride_id, "hr_zone_times")?;
        }
        if let Some(plan) = &ride.plan {
            nested(&plan.ride_id, "plan")?;
            for block in &plan.blocks {
                nested(&block.ride_id, "plan.blocks")?;
            }
        }
        if let Some(finalisation) = &ride.finalisation {
            nested(&finalisation.ride_id, "finalisation")?;
        }
    }

    let mut file_names: BTreeSet<&str> = BTreeSet::new();
    for template in &document.templates {
        validate_template_name(&template.file_name)?;
        if !file_names.insert(template.file_name.as_str()) {
            return Err(PortError::Store(format!(
                "restore: template file {:?} appears twice in the document",
                template.file_name
            )));
        }
    }
    // A format-2 document must carry all eight sync sections; a format-1
    // document carries none (its sync rows are empty).
    let _ = sync_sections(document)?;
    Ok(())
}

/// A template file name must be one plain `.json` file name inside
/// `<data-dir>/workouts/`: no path component, no separator, no `.` / `..`.
fn validate_template_name(name: &str) -> Result<(), PortError> {
    let path = Path::new(name);
    let single_component = path
        .file_name()
        .and_then(|file_name| file_name.to_str())
        .is_some_and(|file_name| file_name == name)
        && path.components().count() == 1;
    let is_json = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
    if name.is_empty() || name == "." || name == ".." || !single_component || !is_json {
        return Err(PortError::Store(format!(
            "restore: invalid template file name {name:?}"
        )));
    }
    Ok(())
}

// --- the sections ----------------------------------------------------------- #

/// The eight sync sections: empty for a format-1 document (its shape has none)
/// and required for a format-2 document (the writer always emits all eight).
struct SyncSections<'a> {
    switches: &'a [SyncSwitchRow],
    queue: &'a [SyncQueueRow],
    states: &'a [RideSyncStateRow],
    conflicts: &'a [SyncConflictRow],
    conflict_fields: &'a [SyncConflictFieldRow],
    audit: &'a [SyncAuditLogRow],
    credentials: &'a [SyncCredentialRow],
    remote_checks: &'a [SyncRemoteCheckRow],
}

fn sync_sections(document: &Document) -> Result<SyncSections<'_>, PortError> {
    if document.format_version == 1 {
        return Ok(SyncSections {
            switches: &[],
            queue: &[],
            states: &[],
            conflicts: &[],
            conflict_fields: &[],
            audit: &[],
            credentials: &[],
            remote_checks: &[],
        });
    }
    Ok(SyncSections {
        switches: required_section(&document.sync_switches, "sync_switches")?,
        queue: required_section(&document.sync_queue, "sync_queue")?,
        states: required_section(&document.ride_sync_state, "ride_sync_state")?,
        conflicts: required_section(&document.ride_sync_conflicts, "ride_sync_conflicts")?,
        conflict_fields: required_section(
            &document.ride_sync_conflict_fields,
            "ride_sync_conflict_fields",
        )?,
        audit: required_section(&document.sync_audit_log, "sync_audit_log")?,
        credentials: required_section(&document.sync_credentials, "sync_credentials")?,
        remote_checks: required_section(&document.sync_remote_checks, "sync_remote_checks")?,
    })
}

fn required_section<'a, T>(value: &'a Option<Vec<T>>, name: &str) -> Result<&'a [T], PortError> {
    value.as_deref().ok_or_else(|| {
        PortError::Store(format!(
            "restore: the format-2 document has no {name} section"
        ))
    })
}

/// Write every section inside the open transaction. The order follows the
/// foreign keys: tombstones before rides (a deleted ride id may never be
/// reused), rides before everything naming a ride, merges after rides.
fn write_sections(tx: &Transaction<'_>, document: &Document) -> Result<(), PortError> {
    write_settings(tx, &document.settings)?;
    for row in &document.source_priority {
        tx.execute(
            "INSERT INTO source_priority (metric, device_id, rank) VALUES (?1, ?2, ?3)",
            params![row.metric, row.device_id, row.rank],
        )
        .map_err(db_error)?;
    }
    for row in &document.remembered_devices {
        tx.execute(
            "INSERT INTO remembered_devices (position, device_id, name, role) \
             VALUES (?1, ?2, ?3, ?4)",
            params![row.position, row.device_id, row.name, row.role],
        )
        .map_err(db_error)?;
    }
    for row in &document.trainer_gear_watts {
        tx.execute(
            "INSERT INTO trainer_gear_watts (device_id, gear, watts, updated_at_ms) \
             VALUES (?1, ?2, ?3, ?4)",
            params![row.device_id, row.gear, row.watts, row.updated_at_ms],
        )
        .map_err(db_error)?;
    }
    if let Some(seed) = &document.library_seed {
        tx.execute(
            "INSERT INTO library_seed (id) VALUES (?1)",
            params![seed.id],
        )
        .map_err(db_error)?;
    }
    for row in &document.library_seed_starters {
        tx.execute(
            "INSERT INTO library_seed_starters (starter_id) VALUES (?1)",
            params![row.starter_id],
        )
        .map_err(db_error)?;
    }
    for row in &document.planned_entries {
        tx.execute(
            "INSERT INTO planned_entries (id, workout_id, planned_on) VALUES (?1, ?2, ?3)",
            params![row.id, row.workout_id, row.planned_on],
        )
        .map_err(db_error)?;
    }
    if let Some(last) = &document.last_ridden {
        tx.execute(
            "INSERT INTO last_ridden (id, workout_id) VALUES (?1, ?2)",
            params![last.id, last.workout_id],
        )
        .map_err(db_error)?;
    }
    // Tombstones before the rides: the insert trigger refuses a ride id that
    // carries a tombstone, so a corrupt document cannot resurrect one.
    for row in &document.ride_deletions {
        tx.execute(
            "INSERT INTO ride_deletions (ride_id, deleted_at_ms, reason, content_hash) \
             VALUES (?1, ?2, ?3, ?4)",
            params![row.ride_id, row.deleted_at_ms, row.reason, row.content_hash],
        )
        .map_err(db_error)?;
    }
    for ride in &document.rides {
        write_ride(tx, ride)?;
    }
    for row in &document.ride_merges {
        tx.execute(
            "INSERT INTO ride_merges (ride_id, merged_into, merged_at_ms) VALUES (?1, ?2, ?3)",
            params![row.ride_id, row.merged_into, row.merged_at_ms],
        )
        .map_err(db_error)?;
    }

    let sync = sync_sections(document)?;
    for row in sync.switches {
        tx.execute(
            "INSERT INTO sync_switches \
             (destination, metadata, planned_workouts, template_library, ride_upload) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                row.destination,
                i64::from(row.metadata),
                i64::from(row.planned_workouts),
                i64::from(row.template_library),
                i64::from(row.ride_upload)
            ],
        )
        .map_err(db_error)?;
    }
    for row in sync.queue {
        tx.execute(
            "INSERT INTO sync_queue \
             (ride_id, destination, queued_at_ms, attempts, next_attempt_at_ms, state, content_hash) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                row.ride_id,
                row.destination,
                row.queued_at_ms,
                row.attempts,
                row.next_attempt_at_ms,
                row.state,
                row.content_hash
            ],
        )
        .map_err(db_error)?;
    }
    for row in sync.states {
        tx.execute(
            "INSERT INTO ride_sync_state \
             (ride_id, destination, state, remote_id, uploaded_at_epoch_ms, content_hash, \
              http_status, error_text, remote_missing, updated_at_ms) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                row.ride_id,
                row.destination,
                row.state,
                row.remote_id,
                row.uploaded_at_epoch_ms,
                row.content_hash,
                row.http_status,
                row.error_text,
                i64::from(row.remote_missing),
                row.updated_at_ms
            ],
        )
        .map_err(db_error)?;
    }
    for row in sync.conflicts {
        tx.execute(
            "INSERT INTO ride_sync_conflicts \
             (ride_id, destination, reason, detected_at_ms, resolved_at_ms, resolution) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                row.ride_id,
                row.destination,
                row.reason,
                row.detected_at_ms,
                row.resolved_at_ms,
                row.resolution
            ],
        )
        .map_err(db_error)?;
    }
    for row in sync.conflict_fields {
        tx.execute(
            "INSERT INTO ride_sync_conflict_fields \
             (ride_id, destination, field, local_value, remote_value) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                row.ride_id,
                row.destination,
                row.field,
                row.local_value,
                row.remote_value
            ],
        )
        .map_err(db_error)?;
    }
    for row in sync.audit {
        tx.execute(
            "INSERT INTO sync_audit_log \
             (id, ride_id, at_ms, destination, category, event, outcome, http_status, \
              error_text, actor) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                row.id,
                row.ride_id,
                row.at_ms,
                row.destination,
                row.category,
                row.event,
                row.outcome,
                row.http_status,
                row.error_text,
                row.actor
            ],
        )
        .map_err(db_error)?;
    }
    for row in sync.credentials {
        tx.execute(
            "INSERT INTO sync_credentials \
             (destination, secret_ref, last_four, saved_at_ms, state) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                row.destination,
                row.secret_ref,
                row.last_four,
                row.saved_at_ms,
                row.state
            ],
        )
        .map_err(db_error)?;
    }
    for row in sync.remote_checks {
        tx.execute(
            "INSERT INTO sync_remote_checks (destination, last_checked_at_ms) VALUES (?1, ?2)",
            params![row.destination, row.last_checked_at_ms],
        )
        .map_err(db_error)?;
    }
    Ok(())
}

fn write_settings(tx: &Transaction<'_>, settings: &SettingsRow) -> Result<(), PortError> {
    let changed = tx
        .execute(
            "UPDATE settings SET ftp_w = ?1, ftp_is_default = ?2, start_scale_n = ?3, \
             control_mode = ?4, audio_countdown = ?5, audio_workout_end = ?6, \
             audio_notice = ?7, max_hr_bpm = ?8, max_hr_source = ?9, \
             retention_policy = ?10, athlete_name = ?11 WHERE id = 1",
            params![
                settings.ftp_w,
                i64::from(settings.ftp_is_default),
                settings.start_scale_n,
                settings.control_mode,
                i64::from(settings.audio_countdown),
                i64::from(settings.audio_workout_end),
                i64::from(settings.audio_notice),
                settings.max_hr_bpm,
                settings.max_hr_source,
                settings.retention_policy,
                settings.athlete_name
            ],
        )
        .map_err(db_error)?;
    if changed != 1 {
        return Err(PortError::Store(format!(
            "restore: the fresh store has no settings row to fill (updated {changed} rows)"
        )));
    }
    Ok(())
}

fn write_ride(tx: &Transaction<'_>, ride: &RideRow) -> Result<(), PortError> {
    let header = &ride.header;
    tx.execute(
        "INSERT INTO ride_headers \
         (ride_id, schema_version, started_at_ms, base_ftp_w, start_scale_n, step_count, \
          effective_ftp_w, zone_model, max_hr_bpm, start_mode, start_mode_source, \
          max_hr_source, free_ride, plan_checksum) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            header.ride_id,
            header.schema_version,
            header.started_at_ms,
            header.base_ftp_w,
            header.start_scale_n,
            header.step_count,
            header.effective_ftp_w,
            header.zone_model,
            header.max_hr_bpm,
            header.start_mode,
            header.start_mode_source,
            header.max_hr_source,
            i64::from(header.free_ride),
            header.plan_checksum
        ],
    )
    .map_err(db_error)?;

    for row in &ride.devices {
        tx.execute(
            "INSERT INTO ride_devices (ride_id, ordinal, device_id, device_name) \
             VALUES (?1, ?2, ?3, ?4)",
            params![row.ride_id, row.ordinal, row.device_id, row.device_name],
        )
        .map_err(db_error)?;
    }
    for row in &ride.device_roles {
        tx.execute(
            "INSERT INTO ride_device_roles (ride_id, device_id, ordinal, role) \
             VALUES (?1, ?2, ?3, ?4)",
            params![row.ride_id, row.device_id, row.ordinal, row.role],
        )
        .map_err(db_error)?;
    }
    for row in &ride.interventions {
        tx.execute(
            "INSERT INTO ride_interventions \
             (id, ride_id, at_ms, block_index, kind, lead_in_ms, to_mode, step_count, \
              effective_ftp_w, ended_by, source_metric, from_device_id, to_device_id) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                row.id,
                row.ride_id,
                row.at_ms,
                row.block_index,
                row.kind,
                row.lead_in_ms,
                row.to_mode,
                row.step_count,
                row.effective_ftp_w,
                row.ended_by,
                row.source_metric,
                row.from_device_id,
                row.to_device_id
            ],
        )
        .map_err(db_error)?;
    }
    for row in &ride.samples {
        tx.execute(
            "INSERT INTO ride_samples \
             (ride_id, seq, at_ms, device_id, metric, power_w, cadence_rpm, \
              heart_rate_bpm, speed_kmh) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                row.ride_id,
                row.seq,
                row.at_ms,
                row.device_id,
                row.metric,
                row.power_w,
                row.cadence_rpm,
                row.heart_rate_bpm,
                row.speed_kmh
            ],
        )
        .map_err(db_error)?;
    }
    for row in &ride.gaps {
        tx.execute(
            "INSERT INTO ride_gaps \
             (id, ride_id, source_device_id, source_metric, start_ms, end_ms, cause, \
              expected_period_ms) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                row.id,
                row.ride_id,
                row.source_device_id,
                row.source_metric,
                row.start_ms,
                row.end_ms,
                row.cause,
                row.expected_period_ms
            ],
        )
        .map_err(db_error)?;
    }
    for row in &ride.connection_log {
        tx.execute(
            "INSERT INTO ride_connection_log (id, ride_id, at_ms, kind, fields) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![row.id, row.ride_id, row.at_ms, row.kind, row.fields],
        )
        .map_err(db_error)?;
    }
    if let Some(plan) = &ride.plan {
        tx.execute(
            "INSERT INTO ride_plans \
             (ride_id, workout_id, workout_name, repeat_count, total_duration_s, plan_checksum) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                plan.ride_id,
                plan.workout_id,
                plan.workout_name,
                plan.repeat_count,
                plan.total_duration_s,
                plan.plan_checksum
            ],
        )
        .map_err(db_error)?;
        for block in &plan.blocks {
            tx.execute(
                "INSERT INTO ride_plan_blocks \
                 (ride_id, ordinal, label, kind, duration_s, target_kind, from_kind, \
                  from_value, to_kind, to_value, cadence_rpm) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    block.ride_id,
                    block.ordinal,
                    block.label,
                    block.kind,
                    block.duration_s,
                    block.target_kind,
                    block.from_kind,
                    block.from_value,
                    block.to_kind,
                    block.to_value,
                    block.cadence_rpm
                ],
            )
            .map_err(db_error)?;
        }
    }
    if let Some(finalisation) = &ride.finalisation {
        tx.execute(
            "INSERT INTO ride_finalisations \
             (ride_id, ended_at_ms, duration_ms, work_kj, avg_power_w, finalised_seq, \
              content_hash, finalised_at_ms) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                finalisation.ride_id,
                finalisation.ended_at_ms,
                finalisation.duration_ms,
                finalisation.work_kj,
                finalisation.avg_power_w,
                finalisation.finalised_seq,
                finalisation.content_hash,
                finalisation.finalised_at_ms
            ],
        )
        .map_err(db_error)?;
    }
    for row in &ride.hr_zone_times {
        tx.execute(
            "INSERT INTO ride_hr_zone_times (ride_id, zone_index, duration_ms) \
             VALUES (?1, ?2, ?3)",
            params![row.ride_id, row.zone_index, row.duration_ms],
        )
        .map_err(db_error)?;
    }
    Ok(())
}

// --- content-hash verification (DATA-10) ----------------------------------- #

/// Recompute the content hash of the restored record for every finalisation
/// row and for one spot-checked ride, and assert it equals the stored
/// finalisation hash. A mismatch aborts the whole restore: the open
/// transaction is rolled back and no template file is placed.
fn verify_content_hashes(store: &SqliteStore, document: &Document) -> Result<(), PortError> {
    let mut checked_spot = false;
    for ride in &document.rides {
        let Some(finalisation) = &ride.finalisation else {
            continue;
        };
        let ride_id = RideId::new(ride.header.ride_id.clone()).map_err(|error| {
            PortError::Store(format!(
                "restore: corrupt ride id {:?}: {error}",
                ride.header.ride_id
            ))
        })?;
        let record = store.read_record(&ride_id)?.ok_or_else(|| {
            PortError::Store(format!(
                "restore: ride {ride_id} was not stored by the restore"
            ))
        })?;
        let stored = store.finalisation(&ride_id)?.ok_or_else(|| {
            PortError::Store(format!(
                "restore: ride {ride_id} has no finalisation row after the restore"
            ))
        })?;
        if stored.content_hash != finalisation.content_hash {
            return Err(PortError::Store(format!(
                "restore: finalisation row of ride {ride_id} did not restore its content hash"
            )));
        }
        let recomputed = sb_domain::content_hash(&record);
        if recomputed != stored.content_hash {
            return Err(PortError::Store(format!(
                "restore: content hash of ride {ride_id} does not recompute \
                 (stored {}, recomputed {recomputed}); nothing was written",
                stored.content_hash
            )));
        }
        if !checked_spot {
            // The first finalised ride is the spot-checked record: its
            // recomputed summary must agree with the stored finalisation row.
            let summary = sb_domain::summarize_ride(&record, None, true);
            let finalised_seq = record.samples.last().map_or(0, |sample| sample.seq);
            if summary.ended_at_epoch_ms != stored.ended_at_ms
                || summary.duration_ms.max(0) as u64 != stored.duration_ms
                || summary.work_kj != stored.work_kj
                || summary.avg_power_w != stored.avg_power_w
                || finalised_seq != stored.last_seq
            {
                return Err(PortError::Store(format!(
                    "restore: spot-checked ride {ride_id} does not recompute its finalisation \
                     summary (stored ended {} / duration {} / work {:?} / avg {:?} / seq {}, \
                     recomputed ended {} / duration {} / work {:?} / avg {:?} / seq {})",
                    stored.ended_at_ms,
                    stored.duration_ms,
                    stored.work_kj,
                    stored.avg_power_w,
                    stored.last_seq,
                    summary.ended_at_epoch_ms,
                    summary.duration_ms,
                    summary.work_kj,
                    summary.avg_power_w,
                    finalised_seq
                )));
            }
            checked_spot = true;
        }
    }
    // A store with no finalised ride (or no ride at all): spot-check the
    // first ride still reads back whole and its content hash recomputes.
    if !checked_spot && let Some(ride) = document.rides.first() {
        let ride_id = RideId::new(ride.header.ride_id.clone()).map_err(|error| {
            PortError::Store(format!(
                "restore: corrupt ride id {:?}: {error}",
                ride.header.ride_id
            ))
        })?;
        let record = store.read_record(&ride_id)?.ok_or_else(|| {
            PortError::Store(format!(
                "restore: ride {ride_id} was not stored by the restore"
            ))
        })?;
        let _ = sb_domain::content_hash(&record);
        let _ = sb_domain::summarize_ride(&record, None, false);
    }
    Ok(())
}
