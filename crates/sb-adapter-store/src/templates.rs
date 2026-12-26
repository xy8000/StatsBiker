//! The template folder (WKT-01, WKT-02, WKT-13, WKT-24; Q21 = a, Q22 = a;
//! BE-23).
//!
//! `<data-dir>/workouts/` **is** the library: one JSON v1 file per template,
//! every valid file appears without an import step and removing a file removes
//! its template without touching ride history (WKT-01). The file's stem is the
//! template id (`starter-sweet-spot-3x20.json` → `starter-sweet-spot-3x20`),
//! so a template's identity survives an edit of its display name. Only files
//! whose name ends in `.json` are template files; anything else in the folder
//! is ignored. v0.1 fixes the folder to `<data-dir>/workouts/`: "configured
//! folder" means the folder the app configures, and an athlete-facing setting
//! to point the library elsewhere is deferred (WKT-01, amended 2026-12-18) —
//! no path crosses the port.
//!
//! # The native format — JSON v1
//!
//! Every file is one object with `deny_unknown_fields`:
//!
//! ```json
//! {
//!   "version": 1,
//!   "name": "Sweet Spot 3 × 20",
//!   "description": "Three twenty-minute blocks at 90 % FTP.",
//!   "sport": "bike",
//!   "starter": true,
//!   "slot_minutes": 90,
//!   "segments": [
//!     { "type": "warmup", "label": "Warm-up", "duration_s": 900,
//!       "target": { "kind": "ramp", "from": "60%", "to": "72%" } },
//!     { "label": "Sweet spot set", "repeat": 3,
//!       "block": [ { "type": "work", "label": "20 min at 90 %", "duration_s": 1200,
//!                    "target": { "kind": "power", "value": "90%" }, "cadence_rpm": 90 } ],
//!       "between": { "type": "recovery", "label": "5 min at 60 %", "duration_s": 300,
//!                    "target": { "kind": "power", "value": "60%" } } },
//!     { "type": "cooldown", "label": "Cool-down", "duration_s": 300,
//!       "target": { "kind": "power", "value": "50%" } }
//!   ]
//! }
//! ```
//!
//! * `version` is required and must be `1` (WKT-02, §8.2): a file without it,
//!   or with a version this build does not know, is invalid like any other
//!   bad file — a template written for a newer format is never guessed at.
//! * `name` and `sport` (`bike`) are required; `description`, `starter`,
//!   `slot_minutes` are optional.
//! * a **segment** is `type` (`warmup` | `work` | `recovery` | `steady` |
//!   `cooldown`), `duration_s` (> 0, whole seconds), `target` and optional
//!   `label`, `cadence_rpm`.
//! * a **repeat group** is `repeat` (1..=99), `block` (the segments of one
//!   repetition) and optional `label`, `between` (the segment placed between
//!   repetitions, never after the last). A template carries **at most one**;
//!   a second one fails to load (§8.2).
//! * a **target** is `{ "kind": "power", "value": "90%" | 200 }` (a percent
//!   string or absolute watts) or `{ "kind": "ramp", "from": …, "to": … }`
//!   with the same two value forms.
//! * `duration_s` and `cadence_rpm` are whole numbers in the domain's own
//!   units: seconds and revolutions per minute.
//!
//! # Validity is the domain's, the counting is the adapter's
//!
//! The file is only parsed here. Whether the parsed template is valid is the
//! domain's decision (`WorkoutTemplate::new` runs `validate`: name, at least
//! one segment, at most one repeat group, durations, repeat counts, cadences,
//! percentage targets), which is why no §8.2 rule is restated in this crate.
//! A file that fails to parse or validate increments
//! [`LibraryLoad::failed`] — the count is everything that leaves the adapter
//! (WKT-13: `Could not load 4 files` over `4 of 8 templates`, no per-file
//! reason) — and the rest of the folder still loads.
//!
//! # The starter library (WKT-24, Q22 = a)
//!
//! The five sessions of §8.12 are embedded in this crate as ordinary native
//! files ([`STARTER_SEEDS`]) and written into the folder **once per starter
//! identity**, on the first open that finds the identity not yet recorded in
//! the store's ledger (`library_seed_starters`, migration 27, #335). They are
//! not special-cased anywhere: the folder is the single source, so deleting a
//! seeded file removes that template from the library and it stays deleted on
//! the next open — the ledger records the identity even when the file was
//! already gone. A starter that a later release adds to [`STARTER_SEEDS`] has
//! no ledger row in an older store, so it is written once on the first open
//! after the upgrade; the migration backfills the four pre-#285 identities for
//! a store carrying the migration-10 `library_seed` marker. The explicit
//! **`Restore starter workouts`** action (WKT-25, BE-74, D-V4-14)
//! re-adds only the missing seeds, matched by starter identity (`starter:
//! true` + the seed's file stem — never by display name), and never
//! overwrites an existing file or an edit. The "once" is a row per starter in
//! the store's own database, not a file in the folder: a fresh store seeds all
//! five, an existing store never re-creates a deleted starter.
//!
//! No step here touches the network (WKT-01): the whole load is one
//! `read_dir` and one `read_to_string` per `.json` file.

use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use sb_domain::{
    ImportedTemplate, LibraryTemplate, RepeatGroup, Segment, SegmentKind, Target, TargetSpec,
    TemplatePart, TemplateProvenance, Watt, WorkoutId, WorkoutImportSource, WorkoutTemplate,
};
use sb_ports::{ImportedTemplatePort, LibraryLoad, LibrarySourcePort, PortError, StarterRestore};
use serde::Deserialize;

use crate::db::{SqliteStore, db_error};

/// The folder under the data directory that is the library (Q21 = a).
pub const WORKOUTS_DIR_NAME: &str = "workouts";

/// The native template format version this build reads (WKT-02, Q21 = a).
pub const TEMPLATE_FORMAT_VERSION: u32 = 1;

/// The five starter templates of §8.12, embedded as ordinary native files in
/// slot order 30 / 60 / 60 / 90 / 120, a shared slot by file name
/// (WKT-24, Q22 = a).
pub const STARTER_SEEDS: [(&str, &str); 5] = [
    (
        "starter-vo2max-30-15.json",
        include_str!("../templates/starter-vo2max-30-15.json"),
    ),
    (
        "starter-norwegian-4x4.json",
        include_str!("../templates/starter-norwegian-4x4.json"),
    ),
    (
        "starter-over-under-3x12.json",
        include_str!("../templates/starter-over-under-3x12.json"),
    ),
    (
        "starter-sweet-spot-3x20.json",
        include_str!("../templates/starter-sweet-spot-3x20.json"),
    ),
    (
        "starter-the-long-ride.json",
        include_str!("../templates/starter-the-long-ride.json"),
    ),
];

/// `<data-dir>/workouts/` behind [`LibrarySourcePort`] (WKT-01, BE-23).
pub struct TemplateFolder {
    dir: PathBuf,
}

impl TemplateFolder {
    /// Open `<data-dir>/workouts/` and seed each starter whose identity the
    /// store has not recorded yet (Q22 = a, #335).
    ///
    /// The ledger is `library_seed_starters` (migration 27): one row per
    /// starter identity already handed to the folder. The first open of a
    /// fresh store writes all five seeds, an upgraded store writes only the
    /// starters added since it was seeded, every later open leaves the folder
    /// exactly as the athlete left it. A seed file that already exists is
    /// never overwritten.
    pub fn open_in_data_dir(
        data_dir: impl AsRef<Path>,
        store: &SqliteStore,
    ) -> Result<Self, PortError> {
        let dir = data_dir.as_ref().join(WORKOUTS_DIR_NAME);
        fs::create_dir_all(&dir).map_err(io_error)?;
        let folder = Self { dir };
        let seeded = store.seeded_starter_ids()?;
        let pending: Vec<(&str, &str)> = STARTER_SEEDS
            .into_iter()
            .filter(|(file_name, _)| !seeded.contains(seed_template_id(file_name)))
            .collect();
        if !pending.is_empty() {
            folder.seed_starter_files(&pending)?;
            let ids: Vec<String> = pending
                .iter()
                .map(|(file_name, _)| seed_template_id(file_name).to_owned())
                .collect();
            store.mark_starters_seeded(&ids)?;
            store.mark_starter_library_seeded()?;
        }
        Ok(folder)
    }

    /// The folder this source reads (for the shell's error messages and the
    /// tests); the port itself never hands a path to a use case.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Open `<data-dir>/workouts/` **for reading only** (SYNC-17, UI-50): no
    /// directory is created and no starter is seeded, so a read that names the
    /// import provenance of the library rows has no side effect. A folder
    /// that is not there yet reads as the empty library (WKT-01).
    pub fn open_existing_in_data_dir(data_dir: impl AsRef<Path>) -> Self {
        Self {
            dir: data_dir.as_ref().join(WORKOUTS_DIR_NAME),
        }
    }

    /// Write the embedded seeds of `pending` whose file is not there yet. A
    /// file that already exists belongs to the athlete: `create_new` refuses
    /// it and the bytes stay untouched — the identity is still recorded by the
    /// caller, so the seed is not attempted again.
    fn seed_starter_files(&self, pending: &[(&str, &str)]) -> Result<(), PortError> {
        for &(file_name, contents) in pending {
            let path = self.dir.join(file_name);
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(mut file) => file.write_all(contents.as_bytes()).map_err(io_error)?,
                // An existing file is the athlete's: never overwrite it.
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(io_error(error)),
            }
        }
        Ok(())
    }

    fn read_template(&self, path: &Path) -> Result<WorkoutTemplate, TemplateFileError> {
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or(TemplateFileError::Identity)?;
        let text = fs::read_to_string(path).map_err(|_| TemplateFileError::Unreadable)?;
        parse_template(stem, &text)
    }

    /// Re-add each missing starter seed and leave every existing file alone
    /// (WKT-25, BE-74, D-V4-14).
    ///
    /// A starter is identified by **starter identity**: a template file whose
    /// id (the file stem) is the seed's stem and whose parsed contents carry
    /// `starter: true` — never by display name. If one exists, the seed is
    /// `kept` and the file is untouched (an edited copy included). A file that
    /// occupies the seed's file name with a different or edited identity is
    /// never overwritten either and the starter is `kept` (no duplicate id can
    /// appear in the library). Only a seed with neither is written and
    /// `added`.
    fn restore_starter_files(&self) -> Result<StarterRestore, PortError> {
        fs::create_dir_all(&self.dir).map_err(io_error)?;
        let mut files: Vec<PathBuf> = Vec::new();
        for entry in fs::read_dir(&self.dir).map_err(io_error)? {
            let path = entry.map_err(io_error)?.path();
            if path.is_file() && is_template_file(&path) {
                files.push(path);
            }
        }

        let mut added = Vec::new();
        let mut kept = Vec::new();
        for (file_name, contents) in STARTER_SEEDS {
            let seed_id = seed_template_id(file_name);
            let mut name_taken = false;
            let mut identity_present = false;
            for path in &files {
                let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
                    continue;
                };
                if stem != seed_id {
                    continue;
                }
                name_taken = true;
                let Ok(text) = fs::read_to_string(path) else {
                    continue;
                };
                if let Ok(template) = parse_template(stem, &text)
                    && template.starter
                {
                    identity_present = true;
                    break;
                }
            }
            if identity_present || name_taken {
                kept.push(seed_id.to_owned());
                continue;
            }
            let path = self.dir.join(file_name);
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(mut file) => {
                    file.write_all(contents.as_bytes()).map_err(io_error)?;
                    added.push(seed_id.to_owned());
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    kept.push(seed_id.to_owned());
                }
                Err(error) => return Err(io_error(error)),
            }
        }
        Ok(StarterRestore { added, kept })
    }
}

/// The template id of a seed file: its stem (the file name without `.json`).
fn seed_template_id(file_name: &str) -> &str {
    file_name
        .strip_suffix(".json")
        .expect("STARTER_SEEDS names end in .json")
}

impl LibrarySourcePort for TemplateFolder {
    fn load(&self) -> Result<LibraryLoad, PortError> {
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            // A folder that is not there holds no template: an empty library,
            // not a failed app start (WKT-01).
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(LibraryLoad {
                    templates: Vec::new(),
                    failed: 0,
                });
            }
            Err(error) => return Err(io_error(error)),
        };

        let mut files: Vec<PathBuf> = Vec::new();
        for entry in entries {
            let path = entry.map_err(io_error)?.path();
            if path.is_file() && is_template_file(&path) {
                files.push(path);
            }
        }
        files.sort();

        let mut templates = Vec::with_capacity(files.len());
        let mut failed = 0u32;
        for path in &files {
            match self.read_template(path) {
                Ok(template) => templates.push(template),
                Err(_reason) => failed += 1,
            }
        }

        // Deterministic library order: the starter sessions by their time
        // slot (30 / 60 / 90 / 120), then the athlete's own templates by file
        // name. File order within a group is the sorted read order above.
        templates
            .sort_by_key(|template| (!template.starter, template.slot_minutes.unwrap_or(u16::MAX)));

        Ok(LibraryLoad { templates, failed })
    }

    fn restore_starter_workouts(&self) -> Result<StarterRestore, PortError> {
        self.restore_starter_files()
    }
}

impl SqliteStore {
    /// The starter identities this store has already handed to the folder
    /// (migration 27, #335): one row per seed stem in
    /// `library_seed_starters`.
    pub(crate) fn seeded_starter_ids(&self) -> Result<BTreeSet<String>, PortError> {
        let mut statement = self
            .conn()
            .prepare("SELECT starter_id FROM library_seed_starters")
            .map_err(db_error)?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(db_error)?;
        let mut ids = BTreeSet::new();
        for row in rows {
            ids.insert(row.map_err(db_error)?);
        }
        Ok(ids)
    }

    /// Record the starter identities whose seed is now in the folder — one
    /// transaction, `INSERT OR IGNORE` per id, so two instances opening the
    /// same store commit the same rows without a race (#282).
    pub(crate) fn mark_starters_seeded(&self, ids: &[String]) -> Result<(), PortError> {
        let tx = self.conn().unchecked_transaction().map_err(db_error)?;
        for id in ids {
            tx.execute(
                "INSERT OR IGNORE INTO library_seed_starters (starter_id) VALUES (?1)",
                [id],
            )
            .map_err(db_error)?;
        }
        tx.commit().map_err(db_error)
    }

    /// Record that the starter library was seeded (migration 10 marker) — one
    /// row, once; keeps the format-1 export's `library_seed` section honest
    /// (`null` only while the store was never seeded).
    pub(crate) fn mark_starter_library_seeded(&self) -> Result<(), PortError> {
        self.conn()
            .execute("INSERT OR IGNORE INTO library_seed (id) VALUES (1)", [])
            .map_err(db_error)?;
        Ok(())
    }
}

/// Whether a path is a template file: a `.json` file (WKT-01, Q21 = a).
pub(crate) fn is_template_file(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
}

fn io_error(error: std::io::Error) -> PortError {
    PortError::Store(format!("template folder: {error}"))
}

/// Why one file did not become a template. Adapter-local: the load counts it
/// and never hands the reason out (WKT-13).
#[derive(Debug, Clone, PartialEq, Eq)]
enum TemplateFileError {
    /// The file could not be read, or its name gives no template id.
    Unreadable,
    Identity,
    /// Not a JSON v1 document of the schema: syntax, an unknown field, a
    /// missing one, a `sport` that is not `bike`, a target value of neither
    /// form.
    Syntax,
    /// `version` is present but not the format version this build reads
    /// (WKT-02).
    Version(u32),
    /// A target object carries the wrong fields for its `kind`, or a value
    /// out of the domain's range.
    Target,
    /// The domain refused the parsed template: §8.2 validation (name, at
    /// least one segment, at most one repeat group, durations, repeat counts,
    /// cadences, percentage targets).
    Invalid,
}

/// Parse one template file into a validated domain template.
fn parse_template(stem: &str, text: &str) -> Result<WorkoutTemplate, TemplateFileError> {
    parse_template_with_provenance(stem, text).map(|(template, _provenance)| template)
}

/// Parse one template file into a validated domain template and the import
/// provenance the file carries (SYNC-17, BE-86): `None` for a starter or the
/// athlete's own template, the `import` block for a template the structured-
/// workout import wrote.
fn parse_template_with_provenance(
    stem: &str,
    text: &str,
) -> Result<(WorkoutTemplate, Option<TemplateProvenance>), TemplateFileError> {
    let file: TemplateFileV1 = serde_json::from_str(text).map_err(|_| TemplateFileError::Syntax)?;
    if file.version != TEMPLATE_FORMAT_VERSION {
        return Err(TemplateFileError::Version(file.version));
    }
    // `sport` is part of the §8.2 model: the deserialiser lets only `bike`
    // through, and the binding keeps the field read rather than ignored.
    let SportV1::Bike = file.sport;
    let id = WorkoutId::new(stem).map_err(|_| TemplateFileError::Identity)?;
    let mut parts = Vec::with_capacity(file.segments.len());
    for part in &file.segments {
        parts.push(part_from(part)?);
    }
    // The domain decides validity: name, at least one segment, at most one
    // repeat group, durations, repeat counts, cadences, targets (§8.2).
    let template = WorkoutTemplate::new(
        id,
        file.name,
        file.description,
        file.starter,
        file.slot_minutes,
        parts,
    )
    .map_err(|_| TemplateFileError::Invalid)?;
    let provenance = match &file.import {
        None => None,
        Some(provenance) => Some(provenance_from(provenance)?),
    };
    Ok((template, provenance))
}

/// The `import` block of a template file as the domain's
/// [`TemplateProvenance`] (SYNC-17, BE-86). An unknown source word, a
/// revision below the first import's or an empty fingerprint is an invalid
/// file — the domain's [`TemplateProvenance::validate`] decides, never a
/// default.
fn provenance_from(import: &ImportV1) -> Result<TemplateProvenance, TemplateFileError> {
    let source = WorkoutImportSource::parse(&import.source).ok_or(TemplateFileError::Invalid)?;
    let provenance = TemplateProvenance {
        source,
        source_workout_id: import.source_id.clone(),
        revision: import.revision,
        source_removed: import.source_removed,
        imported_fingerprint: import.fingerprint.clone(),
    };
    provenance
        .validate()
        .map_err(|_| TemplateFileError::Invalid)?;
    Ok(provenance)
}

fn part_from(part: &PartV1) -> Result<TemplatePart, TemplateFileError> {
    match part {
        PartV1::Segment(segment) => Ok(TemplatePart::Segment(segment_from(segment)?)),
        PartV1::Repeat(group) => {
            let mut block = Vec::with_capacity(group.block.len());
            for segment in &group.block {
                block.push(segment_from(segment)?);
            }
            let between = match &group.between {
                Some(segment) => Some(segment_from(segment)?),
                None => None,
            };
            Ok(TemplatePart::Repeat(RepeatGroup {
                label: group.label.clone(),
                repeats: group.repeat,
                block,
                between,
            }))
        }
    }
}

fn segment_from(segment: &SegmentV1) -> Result<Segment, TemplateFileError> {
    Ok(Segment {
        kind: match segment.kind {
            SegmentKindV1::Warmup => SegmentKind::Warmup,
            SegmentKindV1::Work => SegmentKind::Work,
            SegmentKindV1::Recovery => SegmentKind::Recovery,
            SegmentKindV1::Steady => SegmentKind::Steady,
            SegmentKindV1::Cooldown => SegmentKind::Cooldown,
        },
        label: segment.label.clone(),
        duration_s: segment.duration_s,
        target: target_from(&segment.target)?,
        cadence_rpm: segment.cadence_rpm,
    })
}

fn target_from(target: &TargetV1) -> Result<TargetSpec, TemplateFileError> {
    match target.kind {
        TargetKindV1::Power => {
            if target.from.is_some() || target.to.is_some() {
                return Err(TemplateFileError::Target);
            }
            let value = target.value.as_ref().ok_or(TemplateFileError::Target)?;
            Ok(TargetSpec::Power(target_value(value)?))
        }
        TargetKindV1::Ramp => {
            if target.value.is_some() {
                return Err(TemplateFileError::Target);
            }
            let from = target.from.as_ref().ok_or(TemplateFileError::Target)?;
            let to = target.to.as_ref().ok_or(TemplateFileError::Target)?;
            Ok(TargetSpec::Ramp {
                from: target_value(from)?,
                to: target_value(to)?,
            })
        }
    }
}

fn target_value(value: &TargetValueV1) -> Result<Target, TemplateFileError> {
    match value {
        TargetValueV1::Watts(watts) => Watt::new(*watts)
            .map(Target::Absolute)
            .map_err(|_| TemplateFileError::Target),
        TargetValueV1::Percent(text) => {
            let percent: u16 = text
                .strip_suffix('%')
                .ok_or(TemplateFileError::Target)?
                .parse()
                .map_err(|_| TemplateFileError::Target)?;
            Ok(Target::PercentFtp(percent))
        }
    }
}

// --- the JSON v1 file shape (adapter-private, `deny_unknown_fields`) --------

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TemplateFileV1 {
    version: u32,
    name: String,
    #[serde(default)]
    description: String,
    sport: SportV1,
    #[serde(default)]
    starter: bool,
    #[serde(default)]
    slot_minutes: Option<u16>,
    segments: Vec<PartV1>,
    /// The import provenance of a template the structured-workout import
    /// wrote (SYNC-17, BE-86): the source, the source workout id, the
    /// revision, the `source removed` mark and the fingerprint of the
    /// structure the import last wrote. Absent on a starter or the athlete's
    /// own template.
    #[serde(default)]
    import: Option<ImportV1>,
}

/// The `import` block of a template file (BE-86). Field names are the
/// contract the plan names: `source`, `source_id`, `revision` (+ the
/// `source removed` state and the fingerprint BE-85's provenance carries).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ImportV1 {
    source: String,
    source_id: String,
    revision: u32,
    #[serde(default)]
    source_removed: bool,
    fingerprint: String,
}

/// v0.1 is a cycling trainer: `bike` is the only sport a template can name
/// (§8.2); anything else fails to load.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum SportV1 {
    Bike,
}

/// A segment is the shape with `type`; a repeat group is the shape with
/// `repeat` and `block`. Both structs deny unknown fields, so the untagged
/// choice is unambiguous.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum PartV1 {
    Repeat(RepeatV1),
    Segment(SegmentV1),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RepeatV1 {
    #[serde(default)]
    label: String,
    repeat: u16,
    block: Vec<SegmentV1>,
    #[serde(default)]
    between: Option<SegmentV1>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SegmentV1 {
    #[serde(rename = "type")]
    kind: SegmentKindV1,
    #[serde(default)]
    label: String,
    duration_s: u32,
    target: TargetV1,
    #[serde(default)]
    cadence_rpm: Option<u8>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum SegmentKindV1 {
    Warmup,
    Work,
    Recovery,
    Steady,
    Cooldown,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TargetV1 {
    kind: TargetKindV1,
    #[serde(default)]
    value: Option<TargetValueV1>,
    #[serde(default)]
    from: Option<TargetValueV1>,
    #[serde(default)]
    to: Option<TargetValueV1>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum TargetKindV1 {
    Power,
    Ramp,
}

/// A target value: a JSON number is absolute watts, a string ending in `%` is
/// a percentage of FTP (§8.2).
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum TargetValueV1 {
    Watts(u16),
    Percent(String),
}

/// The template folder behind [`ImportedTemplatePort`] (SYNC-17, BE-86): the
/// structured-workout import reads the library as it is and writes the
/// templates it imported back as ordinary native files with their `import`
/// block.
impl ImportedTemplatePort for TemplateFolder {
    fn library_templates(&self) -> Result<Vec<LibraryTemplate>, PortError> {
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            // No folder, no template — an empty library (WKT-01).
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(io_error(error)),
        };
        let mut files: Vec<PathBuf> = Vec::new();
        for entry in entries {
            let path = entry.map_err(io_error)?.path();
            if path.is_file() && is_template_file(&path) {
                files.push(path);
            }
        }
        files.sort();

        let mut templates: Vec<LibraryTemplate> = Vec::with_capacity(files.len());
        for path in &files {
            let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
                continue;
            };
            let Ok(text) = fs::read_to_string(path) else {
                continue;
            };
            // A file that fails to parse or validate is not a library member
            // (it is counted by `load`, WKT-13, and never guessed at here).
            let Ok((template, provenance)) = parse_template_with_provenance(stem, &text) else {
                continue;
            };
            templates.push(match provenance {
                Some(provenance) => LibraryTemplate::imported(template, provenance),
                None => LibraryTemplate::local(template),
            });
        }
        // The same deterministic library order `load` answers in.
        templates.sort_by_key(|entry| {
            (
                !entry.template.starter,
                entry.template.slot_minutes.unwrap_or(u16::MAX),
            )
        });
        Ok(templates)
    }

    fn write_imported_template(&self, imported: &ImportedTemplate) -> Result<(), PortError> {
        imported
            .template
            .validate()
            .map_err(|error| PortError::Store(format!("template folder: {error}")))?;
        imported
            .provenance
            .validate()
            .map_err(|error| PortError::Store(format!("template folder: {error}")))?;
        let id = imported.template.id.as_str();
        if id.is_empty()
            || id.starts_with('.')
            || id.contains('/')
            || id.contains('\\')
            || id.contains("..")
        {
            return Err(PortError::Store(
                "template folder: the template id cannot name a file".to_string(),
            ));
        }
        let document = template_document(&imported.template, &imported.provenance);
        let mut text = serde_json::to_string_pretty(&document)
            .map_err(|error| PortError::Store(format!("template folder: {error}")))?;
        text.push('\n');
        fs::create_dir_all(&self.dir).map_err(io_error)?;
        // Temp file beside the target, synced, then renamed over it: a failed
        // write never leaves a half template in the library.
        let temp = self.dir.join(format!(".{id}.json.tmp"));
        let path = self.dir.join(format!("{id}.json"));
        let mut file = fs::File::create(&temp).map_err(io_error)?;
        file.write_all(text.as_bytes()).map_err(io_error)?;
        file.sync_all().map_err(io_error)?;
        drop(file);
        fs::rename(&temp, &path).map_err(io_error)?;
        Ok(())
    }
}

/// One imported template as its native JSON v1 file (SYNC-17, BE-86): the
/// same shape `parse_template_with_provenance` reads, with the `import` block
/// carrying the provenance.
fn template_document(
    template: &WorkoutTemplate,
    provenance: &TemplateProvenance,
) -> serde_json::Value {
    use serde_json::{Map, Value, json};

    let mut segments: Vec<Value> = Vec::with_capacity(template.parts.len());
    for part in &template.parts {
        segments.push(match part {
            TemplatePart::Segment(segment) => segment_document(segment),
            TemplatePart::Repeat(group) => {
                let block: Vec<Value> = group.block.iter().map(segment_document).collect();
                let mut object = Map::new();
                object.insert("label".to_string(), json!(group.label));
                object.insert("repeat".to_string(), json!(group.repeats));
                object.insert("block".to_string(), Value::Array(block));
                if let Some(between) = &group.between {
                    object.insert("between".to_string(), segment_document(between));
                }
                Value::Object(object)
            }
        });
    }

    let mut object = Map::new();
    object.insert("version".to_string(), json!(TEMPLATE_FORMAT_VERSION));
    object.insert("name".to_string(), json!(template.name));
    object.insert("description".to_string(), json!(template.description));
    object.insert("sport".to_string(), json!("bike"));
    object.insert("starter".to_string(), json!(template.starter));
    if let Some(slot_minutes) = template.slot_minutes {
        object.insert("slot_minutes".to_string(), json!(slot_minutes));
    }
    object.insert("segments".to_string(), Value::Array(segments));
    object.insert(
        "import".to_string(),
        json!({
            "source": provenance.source.word(),
            "source_id": provenance.source_workout_id,
            "revision": provenance.revision,
            "source_removed": provenance.source_removed,
            "fingerprint": provenance.imported_fingerprint,
        }),
    );
    Value::Object(object)
}

fn segment_document(segment: &Segment) -> serde_json::Value {
    use serde_json::{Map, Value, json};

    let mut object = Map::new();
    object.insert("type".to_string(), json!(segment.kind.as_str()));
    object.insert("label".to_string(), json!(segment.label));
    object.insert("duration_s".to_string(), json!(segment.duration_s));
    object.insert("target".to_string(), target_document(&segment.target));
    if let Some(cadence_rpm) = segment.cadence_rpm {
        object.insert("cadence_rpm".to_string(), json!(cadence_rpm));
    }
    Value::Object(object)
}

fn target_document(spec: &TargetSpec) -> serde_json::Value {
    use serde_json::json;

    match spec {
        TargetSpec::Power(target) => {
            json!({ "kind": "power", "value": target_value_document(*target) })
        }
        TargetSpec::Ramp { from, to } => json!({
            "kind": "ramp",
            "from": target_value_document(*from),
            "to": target_value_document(*to),
        }),
    }
}

fn target_value_document(target: Target) -> serde_json::Value {
    use serde_json::json;

    match target {
        Target::Absolute(watts) => json!(watts.value()),
        Target::PercentFtp(percent) => json!(format!("{percent}%")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_domain::{CADENCE_MAX_RPM, CADENCE_MIN_RPM, MAX_REPEATS, MIN_REPEATS};

    fn minimal(segments: &str) -> String {
        format!(
            r#"{{
                "version": 1,
                "name": "Test template",
                "sport": "bike",
                "segments": [{segments}]
            }}"#
        )
    }

    fn steady() -> &'static str {
        r#"{ "type": "steady", "label": "Steady", "duration_s": 600,
             "target": { "kind": "power", "value": "70%" } }"#
    }

    fn parsed(text: &str) -> Result<WorkoutTemplate, TemplateFileError> {
        parse_template("test-template", text)
    }

    #[test]
    fn a_valid_file_becomes_a_domain_template_with_its_domain_rules_checked() {
        let template = parsed(&minimal(steady())).expect("a minimal valid template loads");
        assert_eq!(template.id.as_str(), "test-template");
        assert_eq!(template.name, "Test template");
        assert_eq!(template.description, "");
        assert!(!template.starter);
        assert_eq!(template.slot_minutes, None);
        assert_eq!(template.parts.len(), 1);
        assert_eq!(template.default_plan().unwrap().total_duration_s, 600);
    }

    #[test]
    fn absolute_watts_ramps_cadence_and_labels_survive_the_parse() {
        let text = r#"{
            "version": 1,
            "name": "Mixed targets",
            "description": "Absolute watts, a ramp and a cadence target.",
            "sport": "bike",
            "slot_minutes": 45,
            "segments": [
                { "type": "warmup", "label": "Warm-up", "duration_s": 300,
                  "target": { "kind": "ramp", "from": 110, "to": "65%" }, "cadence_rpm": 90 },
                { "label": "Set", "repeat": 2,
                  "block": [ { "type": "work", "label": "Work", "duration_s": 60,
                               "target": { "kind": "power", "value": 200 } } ],
                  "between": { "type": "recovery", "label": "Between", "duration_s": 30,
                               "target": { "kind": "power", "value": "55%" } } }
            ]
        }"#;
        let template = parsed(text).expect("mixed targets load");
        assert_eq!(template.slot_minutes, Some(45));
        assert_eq!(template.parts.len(), 2);
        match &template.parts[0] {
            TemplatePart::Segment(segment) => {
                assert_eq!(segment.kind, SegmentKind::Warmup);
                assert_eq!(segment.label, "Warm-up");
                assert_eq!(segment.cadence_rpm, Some(90));
                assert_eq!(
                    segment.target,
                    TargetSpec::Ramp {
                        from: Target::Absolute(Watt::new(110).unwrap()),
                        to: Target::PercentFtp(65),
                    }
                );
            }
            TemplatePart::Repeat(_) => panic!("the first part is a segment"),
        }
        match &template.parts[1] {
            TemplatePart::Repeat(group) => {
                assert_eq!(group.repeats, 2);
                assert_eq!(group.label, "Set");
                assert_eq!(group.block.len(), 1);
                assert_eq!(
                    group.between.as_ref().map(|segment| segment.duration_s),
                    Some(30)
                );
                assert_eq!(
                    group.block[0].target,
                    TargetSpec::Power(Target::Absolute(Watt::new(200).unwrap()))
                );
            }
            TemplatePart::Segment(_) => panic!("the second part is a repeat group"),
        }
    }

    #[test]
    fn a_file_without_a_version_is_refused() {
        let text = r#"{ "name": "No version", "sport": "bike", "segments": [] }"#;
        assert_eq!(parsed(text).unwrap_err(), TemplateFileError::Syntax);
    }

    #[test]
    fn a_file_with_an_unknown_version_is_refused_and_never_guessed_at() {
        let text = r#"{ "version": 2, "name": "From the future", "sport": "bike",
                        "segments": [ { "type": "steady", "duration_s": 60,
                                        "target": { "kind": "power", "value": "70%" } } ] }"#;
        assert_eq!(
            parsed(text).unwrap_err(),
            TemplateFileError::Version(2),
            "WKT-02: a template from a newer format is never guessed at"
        );
        let zero = r#"{ "version": 0, "name": "Old", "sport": "bike", "segments": [] }"#;
        assert_eq!(parsed(zero).unwrap_err(), TemplateFileError::Version(0));
    }

    #[test]
    fn an_unknown_field_is_refused_because_the_schema_denies_them() {
        let text =
            minimal(steady()).replace("\"version\": 1,", "\"version\": 1, \"colour\": \"red\",");
        assert_eq!(parsed(&text).unwrap_err(), TemplateFileError::Syntax);

        // §8.2's dropped ftp_ref is not a field of the format: a file carrying
        // it is refused like any other unknown field.
        let ftp_ref = minimal(steady()).replace(
            "\"sport\": \"bike\",",
            "\"sport\": \"bike\", \"ftp_ref_w\": 280,",
        );
        assert_eq!(parsed(&ftp_ref).unwrap_err(), TemplateFileError::Syntax);

        // ...at every level: the segment, its target, the repeat group.
        let segment_extra = minimal(
            r#"{ "type": "steady", "duration_s": 600, "watts": 200,
                 "target": { "kind": "power", "value": "70%" } }"#,
        );
        assert_eq!(
            parsed(&segment_extra).unwrap_err(),
            TemplateFileError::Syntax
        );
        let target_extra = minimal(
            r#"{ "type": "steady", "duration_s": 600,
                 "target": { "kind": "power", "value": "70%", "smoothing": 5 } }"#,
        );
        assert_eq!(
            parsed(&target_extra).unwrap_err(),
            TemplateFileError::Syntax
        );
        let repeat_extra = minimal(
            r#"{ "label": "Set", "repeat": 2, "rest": 30,
                 "block": [ { "type": "work", "duration_s": 60,
                              "target": { "kind": "power", "value": "90%" } } ] }"#,
        );
        assert_eq!(
            parsed(&repeat_extra).unwrap_err(),
            TemplateFileError::Syntax
        );
    }

    #[test]
    fn a_sport_other_than_bike_and_a_missing_name_fail() {
        let wrong_sport = r#"{ "version": 1, "name": "Run", "sport": "run",
                               "segments": [ { "type": "steady", "duration_s": 60,
                                               "target": { "kind": "power", "value": "70%" } } ] }"#;
        assert_eq!(parsed(wrong_sport).unwrap_err(), TemplateFileError::Syntax);

        let no_name = r#"{ "version": 1, "sport": "bike",
                          "segments": [ { "type": "steady", "duration_s": 60,
                                          "target": { "kind": "power", "value": "70%" } } ] }"#;
        assert_eq!(parsed(no_name).unwrap_err(), TemplateFileError::Syntax);

        let empty_name = minimal(steady()).replace("Test template", "   ");
        assert_eq!(
            parsed(&empty_name).unwrap_err(),
            TemplateFileError::Invalid,
            "§8.2: the name must not be empty"
        );
    }

    #[test]
    fn a_second_repeat_group_fails_to_load() {
        let group = r#"{ "label": "Set", "repeat": 2,
                         "block": [ { "type": "work", "duration_s": 60,
                                      "target": { "kind": "power", "value": "90%" } } ] }"#;
        let text = minimal(&format!("{group}, {group}"));
        assert_eq!(parsed(&text).unwrap_err(), TemplateFileError::Invalid);
    }

    #[test]
    fn invalid_durations_repeat_counts_targets_and_cadences_fail_to_load() {
        // Duration zero.
        let zero_duration = minimal(
            r#"{ "type": "steady", "duration_s": 0,
                 "target": { "kind": "power", "value": "70%" } }"#,
        );
        assert_eq!(
            parsed(&zero_duration).unwrap_err(),
            TemplateFileError::Invalid
        );

        // Repeat count outside 1..=99.
        for repeats in [MIN_REPEATS - 1, MAX_REPEATS + 1] {
            let text = minimal(&format!(
                r#"{{ "label": "Set", "repeat": {repeats},
                      "block": [ {{ "type": "work", "duration_s": 60,
                                    "target": {{ "kind": "power", "value": "90%" }} }} ] }}"#
            ));
            assert_eq!(
                parsed(&text).unwrap_err(),
                TemplateFileError::Invalid,
                "repeat count {repeats} is outside 1..=99"
            );
        }

        // Percentage target out of range.
        let too_hard = minimal(
            r#"{ "type": "work", "duration_s": 60,
                 "target": { "kind": "power", "value": "251%" } }"#,
        );
        assert_eq!(parsed(&too_hard).unwrap_err(), TemplateFileError::Invalid);

        // A percent string without %, a non-number, absolute watts over range.
        for value in [r#""90""#, r#""fast""#, "99999"] {
            let text = minimal(&format!(
                r#"{{ "type": "work", "duration_s": 60,
                      "target": {{ "kind": "power", "value": {value} }} }}"#
            ));
            assert!(parsed(&text).is_err(), "target value {value} must not load");
        }
        let too_many_watts = minimal(
            r#"{ "type": "work", "duration_s": 60,
                 "target": { "kind": "power", "value": 2501 } }"#,
        );
        assert_eq!(
            parsed(&too_many_watts).unwrap_err(),
            TemplateFileError::Target
        );

        // Cadence outside the domain band.
        for cadence in [0, CADENCE_MIN_RPM - 1, CADENCE_MAX_RPM + 1] {
            let text = minimal(&format!(
                r#"{{ "type": "work", "duration_s": 60, "cadence_rpm": {cadence},
                      "target": {{ "kind": "power", "value": "90%" }} }}"#
            ));
            assert_eq!(
                parsed(&text).unwrap_err(),
                TemplateFileError::Invalid,
                "cadence {cadence} rpm is outside 20..=200"
            );
        }
        // A cadence above u8 is not even a number the model can hold.
        let huge = minimal(
            r#"{ "type": "work", "duration_s": 60, "cadence_rpm": 300,
                 "target": { "kind": "power", "value": "90%" } }"#,
        );
        assert_eq!(parsed(&huge).unwrap_err(), TemplateFileError::Syntax);
    }

    #[test]
    fn a_target_must_carry_the_fields_of_its_kind() {
        for target in [
            r#"{ "kind": "power" }"#,
            r#"{ "kind": "power", "value": "90%", "from": "50%" }"#,
            r#"{ "kind": "ramp", "from": "50%" }"#,
            r#"{ "kind": "ramp", "value": "90%" }"#,
            r#"{ "kind": "ramp", "from": 200, "to": "60%", "value": "90%" }"#,
            r#"{ "kind": "heart-rate", "value": 120 }"#,
        ] {
            let text = minimal(&format!(
                r#"{{ "type": "work", "duration_s": 60, "target": {target} }}"#
            ));
            assert!(parsed(&text).is_err(), "target {target} must not load");
        }
        let ramp = minimal(
            r#"{ "type": "warmup", "duration_s": 60,
                 "target": { "kind": "ramp", "from": "50%", "to": 180 } }"#,
        );
        assert!(parsed(&ramp).is_ok(), "a ramp may mix the two value forms");
    }

    #[test]
    fn a_template_with_no_segments_fails_to_load() {
        let text = minimal("");
        assert_eq!(parsed(&text).unwrap_err(), TemplateFileError::Invalid);
    }

    #[test]
    fn a_repeat_group_with_an_empty_block_fails_to_load() {
        let text = minimal(r#"{ "label": "Set", "repeat": 2, "block": [] }"#);
        assert_eq!(parsed(&text).unwrap_err(), TemplateFileError::Invalid);
    }

    #[test]
    fn only_json_files_are_template_files() {
        assert!(is_template_file(Path::new("a.json")));
        assert!(is_template_file(Path::new("a.JSON")));
        assert!(!is_template_file(Path::new("a.txt")));
        assert!(!is_template_file(Path::new("notes.md")));
        assert!(!is_template_file(Path::new("no-extension")));
    }

    #[test]
    fn the_loaded_templates_are_ordered_starters_by_slot_then_own_files() {
        let mut templates = [
            parsed(
                r#"{ "version": 1, "name": "Owner", "sport": "bike",
                     "segments": [ { "type": "steady", "duration_s": 60,
                                     "target": { "kind": "power", "value": "70%" } } ] }"#,
            )
            .unwrap(),
            parsed(
                r#"{ "version": 1, "name": "Sixty", "sport": "bike", "starter": true, "slot_minutes": 60,
                     "segments": [ { "type": "steady", "duration_s": 60,
                                     "target": { "kind": "power", "value": "70%" } } ] }"#,
            )
            .unwrap(),
            parsed(
                r#"{ "version": 1, "name": "Thirty", "sport": "bike", "starter": true, "slot_minutes": 30,
                     "segments": [ { "type": "steady", "duration_s": 60,
                                     "target": { "kind": "power", "value": "70%" } } ] }"#,
            )
            .unwrap(),
        ];
        templates
            .sort_by_key(|template| (!template.starter, template.slot_minutes.unwrap_or(u16::MAX)));
        let names: Vec<&str> = templates
            .iter()
            .map(|template| template.name.as_str())
            .collect();
        assert_eq!(names, vec!["Thirty", "Sixty", "Owner"]);
    }
}
