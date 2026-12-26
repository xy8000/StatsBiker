//! The error-report double (PLT-25, DSN-09): an in-memory `ErrorReportPort`
//! with no file system behind it.
//!
//! The shell and the use-case tests drive the diagnostics crash section over
//! this double: `reports()` answers the files it was given, `clear()` empties
//! them and counts the calls. No directory, no `std::fs`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use sb_ports::{ErrorReportFile, ErrorReportPort, PortError};

#[derive(Debug, Default)]
struct State {
    reports: Vec<ErrorReportFile>,
    clear_calls: u64,
    failing: bool,
}

/// An in-memory `ErrorReportPort` double. Clones share the same state, so a
/// test keeps a handle while the shell owns the port.
#[derive(Debug, Clone, Default)]
pub struct InMemoryErrorReports {
    state: Arc<Mutex<State>>,
    reads: Arc<AtomicU64>,
}

impl InMemoryErrorReports {
    /// A double holding `reports`.
    pub fn new(reports: Vec<ErrorReportFile>) -> Self {
        let double = Self::default();
        double.set_reports(reports);
        double
    }

    fn locked(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Replace the reports the double answers.
    pub fn set_reports(&self, reports: Vec<ErrorReportFile>) {
        self.locked().reports = reports;
    }

    /// Make the next calls fail with a store error (or stop failing).
    pub fn set_failing(&self, failing: bool) {
        self.locked().failing = failing;
    }

    /// How many times the port's `clear()` was called.
    pub fn clear_calls(&self) -> u64 {
        self.locked().clear_calls
    }

    /// How many times the port's `reports()` was called.
    pub fn reads(&self) -> u64 {
        self.reads.load(Ordering::Relaxed)
    }
}

impl ErrorReportPort for InMemoryErrorReports {
    fn reports(&self) -> Result<Vec<ErrorReportFile>, PortError> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        let state = self.locked();
        if state.failing {
            return Err(PortError::Store(
                "the error-report directory is unreadable".to_owned(),
            ));
        }
        Ok(state.reports.clone())
    }

    fn clear(&self) -> Result<(), PortError> {
        let mut state = self.locked();
        state.clear_calls += 1;
        if state.failing {
            return Err(PortError::Store(
                "the error-report directory is unreadable".to_owned(),
            ));
        }
        state.reports.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::ERROR_KIND_RUST_PANIC;

    fn report(name: &str) -> ErrorReportFile {
        ErrorReportFile {
            file_name: name.to_owned(),
            kind: ERROR_KIND_RUST_PANIC,
            timestamp_ms: Some(1_000),
            text: "kind: rust-panic\n".to_owned(),
        }
    }

    #[test]
    fn the_double_answers_and_clears_the_reports_it_was_given() {
        let handle = InMemoryErrorReports::new(vec![report("a.txt"), report("b.txt")]);
        let port = handle.clone();
        assert_eq!(port.reports().expect("answers").len(), 2);
        assert_eq!(handle.reads(), 1);
        port.clear().expect("clears");
        assert_eq!(handle.clear_calls(), 1);
        assert!(handle.reports().expect("answers").is_empty());
    }

    #[test]
    fn the_double_can_fail_like_a_broken_directory() {
        let double = InMemoryErrorReports::new(vec![report("a.txt")]);
        double.set_failing(true);
        assert!(double.reports().is_err());
        assert!(double.clear().is_err());
        double.set_failing(false);
        assert_eq!(double.reports().expect("answers").len(), 1);
    }
}
