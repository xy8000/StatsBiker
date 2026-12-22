//! The library-source double and the shared `LibrarySourcePort` contract
//! (WKT-01, WKT-13, WKT-25; BE-23, BE-74).
//!
//! [`InMemoryLibrary`] answers a [`LibrarySourcePort::load`] with a fixed set
//! of templates and a fixed failure count, so a use case can be driven
//! through the port with no folder and no file I/O. Its
//! `restore_starter_workouts` follows the same identity rule as the folder
//! adapter: a starter is matched by `starter: true` + its template id (the
//! seed stem), never by display name, and an existing template with that id
//! is kept untouched.
//!
//! [`library_source_port_contract`] is the suite every source runs against its
//! real folder (the store adapter calls it from `tests/restore_starters.rs`);
//! the test at the bottom runs the same suite against [`InMemoryLibrary`].

use std::cell::RefCell;

use sb_domain::{WorkoutTemplate, starter_templates};
use sb_ports::{LibraryLoad, LibrarySourcePort, PortError, StarterRestore};

/// A fixed library source: the templates and the failure count it was built
/// with, in that order. `restore_starter_workouts` adds the missing starter
/// templates from `sb_domain::starter_templates()` by starter identity.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InMemoryLibrary {
    templates: RefCell<Vec<WorkoutTemplate>>,
    failed: u32,
    error: Option<PortError>,
}

impl InMemoryLibrary {
    /// A source whose folder holds `templates` and no failed file.
    pub fn new(templates: impl IntoIterator<Item = WorkoutTemplate>) -> Self {
        Self {
            templates: RefCell::new(templates.into_iter().collect()),
            failed: 0,
            error: None,
        }
    }

    /// The same source with `failed` files that did not load.
    pub fn with_failed(mut self, failed: u32) -> Self {
        self.failed = failed;
        self
    }

    /// A source that cannot be read at all: `load` and
    /// `restore_starter_workouts` answer this error.
    pub fn failing(error: PortError) -> Self {
        Self {
            templates: RefCell::new(Vec::new()),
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
            templates: self.templates.borrow().clone(),
            failed: self.failed,
        })
    }

    fn restore_starter_workouts(&self) -> Result<StarterRestore, PortError> {
        if let Some(error) = &self.error {
            return Err(error.clone());
        }
        let existing = self.templates.borrow();
        let mut added = Vec::new();
        let mut kept = Vec::new();
        let mut to_add = Vec::new();
        for seed in starter_templates() {
            let id = seed.id.as_str().to_owned();
            let identity_present = existing
                .iter()
                .any(|template| template.starter && template.id == seed.id);
            let id_taken = existing.iter().any(|template| template.id == seed.id);
            if identity_present || id_taken {
                kept.push(id);
            } else {
                added.push(id);
                to_add.push(seed);
            }
        }
        drop(existing);
        self.templates.borrow_mut().extend(to_add);
        Ok(StarterRestore { added, kept })
    }
}

/// The `LibrarySourcePort` contract for the starter restore (WKT-25, BE-74,
/// D-V4-14).
///
/// `fresh` returns a new source with an **empty** library — no template file
/// at all (for the folder adapter, a folder whose seeded files were removed;
/// for the testkit, an empty [`InMemoryLibrary`]).
pub fn library_source_port_contract(mut fresh: impl FnMut() -> Box<dyn LibrarySourcePort>) {
    let expected: Vec<String> = starter_templates()
        .iter()
        .map(|template| template.id.as_str().to_owned())
        .collect();
    assert_eq!(expected.len(), 5, "five starter workouts (WKT-24)");

    // 1. A fresh/empty source loads no template and restores all five.
    {
        let source = fresh();
        let before = source.load().expect("an empty source loads");
        assert_eq!(before.loaded(), 0);
        assert_eq!(before.failed, 0);

        let restored = source
            .restore_starter_workouts()
            .expect("restore on an empty source");
        assert_eq!(
            restored.added, expected,
            "every missing starter is written from the seed, in canonical order"
        );
        assert!(restored.kept.is_empty());
        assert_eq!(restored.added_count(), 5);
        assert_eq!(restored.kept_count(), 0);

        let after = source.load().expect("the library loads after restore");
        assert_eq!(after.loaded(), 5);
        assert_eq!(after.failed, 0);
        let mut ids: Vec<String> = after
            .templates
            .iter()
            .map(|template| template.id.as_str().to_owned())
            .collect();
        ids.sort();
        let mut expected_sorted = expected.clone();
        expected_sorted.sort();
        assert_eq!(
            ids, expected_sorted,
            "no duplicate id appears in the library"
        );
        assert!(after.templates.iter().all(|template| template.starter));
    }

    // 2. Running restore a second time adds nothing and keeps all five.
    {
        let source = fresh();
        let first = source
            .restore_starter_workouts()
            .expect("first restore on an empty source");
        assert_eq!(first.added_count(), 5);
        let second = source
            .restore_starter_workouts()
            .expect("second restore on a restored source");
        assert!(second.added.is_empty(), "a second restore adds nothing");
        assert_eq!(second.kept, expected);
        assert_eq!(second.kept_count(), 5);
        assert_eq!(
            source.load().expect("reload after second restore").loaded(),
            5
        );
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
        assert!(matches!(
            source.restore_starter_workouts(),
            Err(PortError::Store(_))
        ));
    }

    #[test]
    fn in_memory_library_passes_the_library_source_port_contract() {
        library_source_port_contract(|| Box::new(InMemoryLibrary::default()));
    }

    #[test]
    fn the_double_keeps_an_edited_starter_and_restores_only_the_missing_two() {
        let mut templates = starter_templates();
        templates.remove(1);
        templates.remove(2);
        templates[0].name = "My Edited VO2".to_owned();
        let source = InMemoryLibrary::new(templates);
        let restored = source.restore_starter_workouts().unwrap();
        assert_eq!(
            restored.added,
            vec!["starter-norwegian-4x4", "starter-sweet-spot-3x20"]
        );
        assert_eq!(
            restored.kept,
            vec![
                "starter-vo2max-30-15",
                "starter-over-under-3x12",
                "starter-the-long-ride"
            ]
        );
        let load = source.load().unwrap();
        assert_eq!(load.loaded(), 5);
        assert!(
            load.templates
                .iter()
                .any(|template| template.name == "My Edited VO2")
        );
    }
}
