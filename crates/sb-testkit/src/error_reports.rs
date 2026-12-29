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
    write_calls: u64,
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

    /// How many times the port's `write_report()` was called.
    pub fn write_calls(&self) -> u64 {
        self.locked().write_calls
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

    /// The double mirrors the adapter's name rule: `<stem>-<epoch>.txt`, with
    /// the kind word the stem names.
    fn write_report(&self, stem: &str, epoch_ms: u64, text: &str) -> Result<String, PortError> {
        let mut state = self.locked();
        state.write_calls += 1;
        if state.failing {
            return Err(PortError::Store(
                "the error-report directory is unreadable".to_owned(),
            ));
        }
        let file_name = format!("{stem}-{epoch_ms}.txt");
        let kind = match stem {
            "start-error" => sb_ports::ERROR_KIND_START_ERROR,
            "rust-panic" => sb_ports::ERROR_KIND_RUST_PANIC,
            "kotlin-init" => sb_ports::ERROR_KIND_KOTLIN_INIT,
            "android" => sb_ports::ERROR_KIND_ANDROID,
            _ => sb_ports::ERROR_KIND_REPORT,
        };
        state.reports.push(ErrorReportFile {
            file_name: file_name.clone(),
            kind,
            timestamp_ms: Some(epoch_ms),
            text: text.to_owned(),
        });
        Ok(file_name)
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
    fn the_double_records_a_written_report_with_the_adapters_name_rule() {
        let double = InMemoryErrorReports::new(vec![]);
        let name = double
            .write_report("start-error", 2_000, "kind: start-error\n")
            .expect("the double writes");
        assert_eq!(name, "start-error-2000.txt");
        assert_eq!(double.write_calls(), 1);
        let reports = double.reports().expect("answers");
        assert_eq!(reports[0].file_name, "start-error-2000.txt");
        assert_eq!(reports[0].kind, sb_ports::ERROR_KIND_START_ERROR);
        assert_eq!(reports[0].timestamp_ms, Some(2_000));
        assert_eq!(reports[0].text, "kind: start-error\n");

        // Every stem the crash capturers write maps to its kind word; an
        // unknown stem reads as the generic report.
        for (stem, kind) in [
            ("rust-panic", sb_ports::ERROR_KIND_RUST_PANIC),
            ("kotlin-init", sb_ports::ERROR_KIND_KOTLIN_INIT),
            ("android", sb_ports::ERROR_KIND_ANDROID),
            ("other", sb_ports::ERROR_KIND_REPORT),
        ] {
            double
                .write_report(stem, 3, "x")
                .expect("the double writes");
            let written = double.reports().expect("answers");
            assert_eq!(
                written
                    .iter()
                    .find(|report| report.file_name == format!("{stem}-3.txt"))
                    .map(|report| report.kind),
                Some(kind),
                "{stem}"
            );
        }

        double.set_failing(true);
        let calls = double.write_calls();
        assert!(double.write_report("start-error", 1, "x").is_err());
        assert_eq!(double.write_calls(), calls + 1);
        assert!(double.reports().is_err());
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
