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
}
