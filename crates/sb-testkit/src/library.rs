//! The library-source double (WKT-01, WKT-13, BE-23).
//!
//! [`InMemoryLibrary`] answers a [`LibrarySourcePort::load`] with a fixed set
//! of templates and a fixed failure count, so a use case can be driven
//! through the port with no folder and no file I/O.

use sb_domain::WorkoutTemplate;
use sb_ports::{LibraryLoad, LibrarySourcePort, PortError};

/// A fixed library source: the templates and the failure count it was built
/// with, in that order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InMemoryLibrary {
    templates: Vec<WorkoutTemplate>,
    failed: u32,
    error: Option<PortError>,
}

impl InMemoryLibrary {
    /// A source whose folder holds `templates` and no failed file.
    pub fn new(templates: impl IntoIterator<Item = WorkoutTemplate>) -> Self {
        Self {
            templates: templates.into_iter().collect(),
            failed: 0,
            error: None,
        }
    }

    /// The same source with `failed` files that did not load.
    pub fn with_failed(mut self, failed: u32) -> Self {
        self.failed = failed;
        self
    }

    /// A source that cannot be read at all: `load` answers this error.
    pub fn failing(error: PortError) -> Self {
        Self {
            templates: Vec::new(),
            failed: 0,
            error: Some(error),
        }
    }
}

impl LibrarySourcePort for InMemoryLibrary {
    fn load(&self) -> Result<LibraryLoad, PortError> {
        if let Some(error) = &self.error {
            return Err(error.clone());
        }
        Ok(LibraryLoad {
            templates: self.templates.clone(),
            failed: self.failed,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_double_answers_what_it_was_built_with() {
        let source = InMemoryLibrary::new(sb_domain::starter_templates()).with_failed(3);
        let load = source.load().unwrap();
        assert_eq!(load.loaded(), 5);
        assert_eq!(load.failed, 3);
        assert_eq!(load.attempted(), 8, "WKT-13: 5 of 8 templates");
    }

    #[test]
    fn a_failing_double_answers_the_port_error() {
        let source = InMemoryLibrary::failing(PortError::Store("unreadable".into()));
        assert!(matches!(source.load(), Err(PortError::Store(_))));
    }
}
