//! The local store (PLT-17, DATA-01, DATA-11, DATA-12, DATA-13, ADR-0004,
//! ADR-0007).
//!
//! One SQLite database per client under the data dir
//! (`<data-dir>/statsbiker.db`), behind [`SqliteStore`]. The schema is
//! versioned with `PRAGMA user_version` and numbered migrations applied in a
//! transaction at open (Q20, ADR-0007):
//!
//! * **migration 1** holds the typed `settings` table behind
//!   [`SettingsPort`](sb_ports::SettingsPort) (BE-01, PLT-17, WKT-16, WKT-17);
//! * **migration 2** holds the insert-only ride record — header, device list
//!   and role assignment, interventions and samples — behind
//!   [`RideLogPort`](sb_ports::RideLogPort) (BE-03, DATA-01, DATA-02, DATA-13,
//!   DATA-14);
//! * **migration 3** rebuilds `ride_interventions` to widen its `step_count`
//!   CHECK to the ride's step count `d` range (-150..=150), keeping the rows,
//!   the index and the insert-only triggers (BE-03 follow-up);
//! * **migration 4** adds the raw `speed_kmh` sample column (ADR-0009);
//! * **migration 5** adds the typed `source_priority` table and the
//!   `source_switch` intervention kind (BE-16);
//! * **migration 6** adds the typed `remembered_devices` table behind
//!   [`RememberedDevicesPort`](sb_ports::RememberedDevicesPort) (BE-17,
//!   DEV-11);
//! * **migration 10** adds the one-row `library_seed` marker behind the
//!   one-time seeding of the starter template files (BE-23, WKT-24, Q22 = a);
//! * **migration 11** adds the typed `planned_entries` table and the one-row
//!   `last_ridden` value behind
//!   [`PlannedEntryPort`](sb_ports::PlannedEntryPort) (BE-24, WKT-20, §8.10);
//! * **migration 12** adds the nullable `ride_headers.plan_checksum` column
//!   that records the adjusted plan's checksum on the immutable ride header
//!   (BE-25, WKT-10, ADR-0019).
//!
//! The template folder lives beside the database: `<data-dir>/workouts/*.json`
//! is the library (WKT-01, Q21 = a) and [`TemplateFolder`] reads it behind
//! [`LibrarySourcePort`](sb_ports::LibrarySourcePort) (BE-23).
//!
//! The on-disk format is the adapter's private business: nothing above this
//! crate can name the SQL schema, and the only on-disk representation *is* a
//! documented relational schema — not a JSON blob (Q20). DATA-12's
//! "serialisable into a documented format" is met by the read-only full-store
//! dump of [`FullStoreExport`] (BE-43, Q34 = a): one deterministic JSON
//! document covering every stored table and the raw template files behind
//! [`StoreExportPort`](sb_ports::StoreExportPort), specified field by field in
//! `docs/architecture/full-store-export.md`. The other file format this
//! adapter owns is the template file of WKT-02 (JSON v1), documented on the
//! adapter's `templates` module and in the README.

#![forbid(unsafe_code)]

mod cluster;
mod cluster_replication;
mod cluster_session;
mod db;
mod duplicates;
mod export;
mod gear_watts;
mod history;
mod import_audit;
mod link_state;
mod planned;
mod remembered;
mod restore;
mod retention;
mod ride;
mod schema;
mod settings;
mod sync_athlete_values;
mod sync_credentials;
mod sync_field_mapping;
mod sync_queue;
mod sync_remote_check;
mod sync_switches;
mod templates;

pub use db::{BUSY_TIMEOUT, CURRENT_SCHEMA_VERSION, DATABASE_FILE_NAME, SqliteStore};
pub use export::FullStoreExport;
pub use restore::FullStoreRestore;
pub use schema::BACKUPS_DIR_NAME;
pub use templates::{STARTER_SEEDS, TEMPLATE_FORMAT_VERSION, TemplateFolder, WORKOUTS_DIR_NAME};
