//! The library-source port (WKT-01, WKT-02, WKT-13, Q21 = a, BE-23).
//!
//! The library is a folder of native template files: every valid file in it
//! appears without an import step and removing a file removes it from the
//! library (WKT-01). The source owns the file format and the validation — the
//! adapter parses JSON v1 and asks the domain whether the template is valid —
//! and answers the templates that loaded plus **how many** files failed. The
//! per-file reason stays inside the adapter: WKT-13 shows the count only.
//!
//! Nothing here reads a file: a port that could be implemented by a `Vec` is
//! a port a use case can be tested against without a folder (ADR-0005).
//!
//! BE-74 (WKT-25, D-V4-14) adds [`LibrarySourcePort::restore_starter_workouts`]:
//! re-add any of the five starters that is missing, matched by **starter
//! identity** (`starter: true` + the starter id — the seed's file stem), never
//! by display name. An existing file of that identity — an edited copy
//! included — is left untouched, nothing is deleted and no edit is overwritten.

use sb_domain::WorkoutTemplate;

use crate::error::PortError;

/// The outcome of one load of the template folder (WKT-01, WKT-13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryLoad {
    /// The templates that parsed and validated, in the source's own
    /// deterministic order.
    pub templates: Vec<WorkoutTemplate>,
    /// How many template files failed to parse or validate. The reason never
    /// leaves the adapter (WKT-13: one count, no per-file message).
    pub failed: u32,
}

impl LibraryLoad {
    /// Template files successfully parsed into templates — WKT-13's
    /// `loadedCount`.
    pub fn loaded(&self) -> u32 {
        u32::try_from(self.templates.len()).unwrap_or(u32::MAX)
    }

    /// Every template file the load attempted: `loaded + failed` is the
    /// denominator of WKT-13's `4 of 8 templates`.
    pub fn attempted(&self) -> u32 {
        self.loaded().saturating_add(self.failed)
    }
}

/// The outcome of one restore of the starter library (WKT-25, BE-74,
/// D-V4-14): which starters were missing and re-added, and which identities
/// were already present and left untouched. The strings are the starter
/// template ids — the seed file stems, e.g. `starter-sweet-spot-3x20`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StarterRestore {
    /// Starter identities that were missing and written from the seeds.
    pub added: Vec<String>,
    /// Starter identities already present in the source, left untouched.
    pub kept: Vec<String>,
}

impl StarterRestore {
    /// How many starters were re-added — the `added` count WKT-25 reports.
    pub fn added_count(&self) -> u32 {
        u32::try_from(self.added.len()).unwrap_or(u32::MAX)
    }

    /// How many starters were already there — the `kept` count WKT-25 reports.
    pub fn kept_count(&self) -> u32 {
        u32::try_from(self.kept.len()).unwrap_or(u32::MAX)
    }
}

/// Where the library comes from (WKT-01): one folder of native template files.
/// `load` is the whole read — there is no import step and no per-file lookup.
pub trait LibrarySourcePort {
    /// Read every template file of the library.
    ///
    /// A file that fails to parse or validate is counted in
    /// [`LibraryLoad::failed`] and never fails the load: the rest of the
    /// library stays visible (WKT-13). Only a source that cannot be read at
    /// all — a missing permission, an unreadable directory — is an `Err`.
    fn load(&self) -> Result<LibraryLoad, PortError>;

    /// Restore the five starter workouts of the library (WKT-25, BE-74,
    /// D-V4-14).
    ///
    /// Each starter is matched by **starter identity** (`starter: true` + the
    /// starter id — the seed's file stem), never by display name. A missing
    /// starter is written from the embedded seed; a file of that identity — an
    /// edited copy included — is left untouched and counted in
    /// [`StarterRestore::kept`]. Nothing is deleted, and a file whose name is
    /// taken by a different or edited identity is never overwritten. Only a
    /// source that cannot be read or written at all is an `Err`.
    fn restore_starter_workouts(&self) -> Result<StarterRestore, PortError>;
}

/// Where the structured-workout import reads and writes the library (SYNC-17,
/// BE-86).
///
/// The library folder is the single source of every template (WKT-01): an
/// imported template is an ordinary template file that carries its import
/// provenance beside its structure (BE-85's [`TemplateProvenance`]: the
/// source, the source workout id, the revision, the `source removed` mark and
/// the fingerprint of the structure the import last wrote).
///
/// **Reading.** `library_templates` answers every template the library holds
/// with the provenance it carries — `None` for a starter or an athlete's own
/// template — so the reconciliation of BE-85 sees the library as it is and
/// never writes over a template that carries no provenance.
///
/// **Writing.** `write_imported_template` writes one imported template with
/// its provenance: a new file when the library does not hold it yet, the
/// template's own file replaced in place when a re-import updated it or its
/// source disappeared or came back. The file's identity is the template's id;
/// an existing file of another identity is never touched, and nothing is
/// deleted. A template written here is an ordinary library member: the
/// athlete can preview, adjust, copy and delete it like any other (WKT-24).
pub trait ImportedTemplatePort {
    /// Every template the library holds, in the library's own deterministic
    /// order, each with its import provenance when it carries one.
    fn library_templates(&self) -> Result<Vec<sb_domain::LibraryTemplate>, PortError>;

    /// Write one imported template with its provenance (add it, or replace
    /// the library's copy of the same id in place).
    fn write_imported_template(
        &self,
        imported: &sb_domain::ImportedTemplate,
    ) -> Result<(), PortError>;
}
