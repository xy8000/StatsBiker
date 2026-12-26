//! The error-report read and delete use cases (PLT-25, DSN-09 diagnostics
//! error-report surface).
//!
//! The app's crash capturers write into `<data-dir>/errors/`; this is the
//! inside of the hexagon that reads them back for the Diagnostics screen and
//! the report export, and deletes them on the explicit operator action. It
//! knows no path and no file system: [`ErrorReportPort`] answers the files,
//! this module orders them newest first, caps the answer and hands the
//! view-shaped [`ErrorReport`] rows on.
//!
//! * **Ordering.** Newest first by the timestamp the file name (or the
//!   `launch.log` breadcrumb) carries; a report without a timestamp sorts
//!   last; equal timestamps order by file name.
//! * **Cap.** At most [`MAX_ERROR_REPORTS`] reports and at most
//!   [`MAX_ERROR_REPORT_BYTES`] bytes of report text in total — the same
//!   budget the writers' directory cap holds. The newest report is always
//!   carried (its text runs to the budget); further reports follow while the
//!   budget lasts, and a report that does not fit whole is dropped rather than
//!   handed over half.
//! * **Delete.** An explicit action clears the directory; the read after it
//!   answers empty.

use sb_ports::{ErrorReportFile, ErrorReportPort};

use crate::error::AppError;

/// The most reports the Diagnostics surface carries.
pub const MAX_ERROR_REPORTS: usize = 10;
/// The most report text (in bytes, over all reports) the read answers.
pub const MAX_ERROR_REPORT_BYTES: usize = 256 * 1024;

/// One error report the diagnostics screen shows and the report export
/// carries: the file's name, the kind word its name encodes, the timestamp
/// and the report's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorReport {
    pub file_name: String,
    pub kind: &'static str,
    pub timestamp_ms: Option<u64>,
    pub text: String,
}

/// Read the error reports: newest first, at most [`MAX_ERROR_REPORTS`] reports
/// and [`MAX_ERROR_REPORT_BYTES`] bytes of text. A missing directory is an
/// empty list (the port's contract), never an error.
pub fn error_reports(port: &dyn ErrorReportPort) -> Result<Vec<ErrorReport>, AppError> {
    let files = port.reports().map_err(AppError::Port)?;
    Ok(order_reports(files))
}

/// Order and cap the reports (the pure half of [`error_reports`]): newest
/// first, no timestamp last, at most [`MAX_ERROR_REPORTS`] and
/// [`MAX_ERROR_REPORT_BYTES`] bytes of text.
pub fn order_reports(files: Vec<ErrorReportFile>) -> Vec<ErrorReport> {
    let mut files = files;
    files.sort_by(
        |left, right| match (left.timestamp_ms, right.timestamp_ms) {
            (Some(left_ts), Some(right_ts)) => right_ts
                .cmp(&left_ts)
                .then_with(|| left.file_name.cmp(&right.file_name)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => left.file_name.cmp(&right.file_name),
        },
    );
    let mut budget = MAX_ERROR_REPORT_BYTES;
    let mut reports = Vec::new();
    for (index, file) in files.into_iter().enumerate() {
        if reports.len() >= MAX_ERROR_REPORTS {
            break;
        }
        let bytes = file.text.len();
        if index > 0 && bytes > budget {
            // The newest report is always carried; further reports only when
            // they fit whole.
            if bytes > budget {
                continue;
            }
        }
        let (text, used) = if bytes <= budget {
            (file.text, bytes)
        } else {
            (truncate_at_char_boundary(&file.text, budget), budget)
        };
        budget -= used;
        reports.push(ErrorReport {
            file_name: file.file_name,
            kind: file.kind,
            timestamp_ms: file.timestamp_ms,
            text,
        });
    }
    reports
}

/// Cut `text` to at most `max_bytes` bytes without splitting a character.
fn truncate_at_char_boundary(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

/// Delete every error report the directory holds (the explicit operator
/// action). A missing directory is a no-op.
pub fn clear_error_reports(port: &dyn ErrorReportPort) -> Result<(), AppError> {
    port.clear().map_err(AppError::Port)
}

/// The version line of the plain-text error-report export and the header of
/// an empty list.
pub const ERROR_REPORTS_EXPORT_VERSION: u32 = 1;

/// Render error reports as one plain-text file (`Export` on the Error reports
/// screen): a header line, then each report's kind, file name, timestamp and
/// its full text verbatim. One report and all reports use the same shape, and
/// the text the Diagnostics export carries is the same text — nothing is
/// summarised and nothing is uploaded.
pub fn error_reports_export_text(reports: &[ErrorReport]) -> String {
    let mut out = format!(
        "# statsbiker error reports v{ERROR_REPORTS_EXPORT_VERSION}\n# reports {}\n",
        reports.len()
    );
    for (index, report) in reports.iter().enumerate() {
        out.push_str(&format!(
            "\n# --- report {} of {} ---\nkind: {}\nfile: {}\ntimestamp: {}\n\n",
            index + 1,
            reports.len(),
            report.kind,
            report.file_name,
            report
                .timestamp_ms
                .map(|value| value.to_string())
                .unwrap_or_default()
        ));
        out.push_str(&report.text);
        if !report.text.ends_with('\n') {
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::{ERROR_KIND_ANDROID, ERROR_KIND_LAUNCH, ERROR_KIND_RUST_PANIC, PortError};
    use sb_testkit::InMemoryErrorReports;

    fn file(name: &str, kind: &'static str, timestamp: Option<u64>, text: &str) -> ErrorReportFile {
        ErrorReportFile {
            file_name: name.to_owned(),
            kind,
            timestamp_ms: timestamp,
            text: text.to_owned(),
        }
    }

    struct Refusing;

    impl ErrorReportPort for Refusing {
        fn reports(&self) -> Result<Vec<ErrorReportFile>, PortError> {
            Err(PortError::Store(
                "the error-report directory is unreadable".to_owned(),
            ))
        }

        fn clear(&self) -> Result<(), PortError> {
            Err(PortError::Store(
                "the error-report directory is unreadable".to_owned(),
            ))
        }
    }

    /// The read answers the port's reports newest first: the newest report
    /// first, a report without a timestamp last, equal timestamps by name.
    #[test]
    fn the_read_orders_the_reports_newest_first_and_untimed_last() {
        let port = InMemoryErrorReports::new(vec![
            file("old.txt", ERROR_KIND_RUST_PANIC, Some(1_000), "old"),
            file("untimed.txt", ERROR_KIND_RUST_PANIC, None, "untimed"),
            file("b.txt", ERROR_KIND_ANDROID, Some(3_000), "b"),
            file("a.txt", ERROR_KIND_ANDROID, Some(3_000), "a"),
            file("new.txt", ERROR_KIND_RUST_PANIC, Some(5_000), "new"),
            file("launch.log", ERROR_KIND_LAUNCH, Some(4_000), "4 launch"),
        ]);
        let reports = error_reports(&port).expect("the read answers");
        let names: Vec<&str> = reports.iter().map(|r| r.file_name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "new.txt",
                "launch.log",
                "a.txt",
                "b.txt",
                "old.txt",
                "untimed.txt"
            ]
        );
        assert_eq!(reports[0].text, "new");
        assert_eq!(reports[0].timestamp_ms, Some(5_000));
        assert_eq!(reports[0].kind, ERROR_KIND_RUST_PANIC);

        // Two untimed reports order by file name.
        let untimed = order_reports(vec![
            file("zeta.txt", ERROR_KIND_RUST_PANIC, None, "z"),
            file("alpha.txt", ERROR_KIND_RUST_PANIC, None, "a"),
        ]);
        assert_eq!(untimed[0].file_name, "alpha.txt");
        assert_eq!(untimed[1].file_name, "zeta.txt");
    }

    /// The cap holds: at most ten reports, newest kept and oldest dropped.
    #[test]
    fn the_read_caps_at_ten_reports_keeping_the_newest() {
        let files: Vec<ErrorReportFile> = (0..15u64)
            .map(|index| {
                file(
                    &format!("report-{index}.txt"),
                    ERROR_KIND_RUST_PANIC,
                    Some(1_000 + index),
                    "text",
                )
            })
            .collect();
        let reports = order_reports(files);
        assert_eq!(reports.len(), MAX_ERROR_REPORTS);
        assert_eq!(
            reports.first().expect("a report").file_name,
            "report-14.txt"
        );
        assert_eq!(reports.last().expect("a report").file_name, "report-5.txt");
    }

    /// The byte budget holds: the newest report is always carried (its text
    /// runs to the budget), further reports only when they fit whole.
    #[test]
    fn the_read_caps_the_total_text_bytes_newest_first() {
        let big = "x".repeat(MAX_ERROR_REPORT_BYTES - 10);
        let small = "y".repeat(5);
        let medium = "z".repeat(20);
        let reports = order_reports(vec![
            file("newest.txt", ERROR_KIND_RUST_PANIC, Some(3), &big),
            file("medium.txt", ERROR_KIND_RUST_PANIC, Some(2), &medium),
            file("small.txt", ERROR_KIND_RUST_PANIC, Some(1), &small),
        ]);
        // 10 bytes budget left after the newest: the 20-byte report is
        // dropped, the 5-byte one fits.
        let names: Vec<&str> = reports.iter().map(|r| r.file_name.as_str()).collect();
        assert_eq!(names, vec!["newest.txt", "small.txt"]);
        assert_eq!(reports[0].text.len(), MAX_ERROR_REPORT_BYTES - 10);

        // A single report larger than the budget is truncated to it, at a
        // character boundary.
        let oversized = "ä".repeat(MAX_ERROR_REPORT_BYTES); // 2 bytes per char
        let truncated = order_reports(vec![file(
            "only.txt",
            ERROR_KIND_RUST_PANIC,
            Some(1),
            &oversized,
        )]);
        assert_eq!(truncated.len(), 1);
        assert!(truncated[0].text.len() <= MAX_ERROR_REPORT_BYTES);
        assert_eq!(truncated[0].text.len() % 2, 0);
        assert_eq!(truncate_at_char_boundary("short", 10), "short");
    }

    /// The delete action clears the directory; the read after it is empty and
    /// the delete is recorded as one call.
    #[test]
    fn the_delete_clears_the_reports() {
        let port = InMemoryErrorReports::new(vec![
            file("a.txt", ERROR_KIND_RUST_PANIC, Some(1), "a"),
            file("b.txt", ERROR_KIND_ANDROID, Some(2), "b"),
        ]);
        assert_eq!(error_reports(&port).expect("answers").len(), 2);
        clear_error_reports(&port).expect("the delete answers");
        assert_eq!(port.clear_calls(), 1);
        assert!(error_reports(&port).expect("answers").is_empty());
    }

    /// A port failure is a loud error on both calls, never an empty answer.
    #[test]
    fn a_port_failure_is_an_error_not_an_empty_list() {
        let error = error_reports(&Refusing).expect_err("the read fails");
        assert!(matches!(error, AppError::Port(PortError::Store(_))));
        assert!(error.to_string().contains("unreadable"));
        let clear_error = clear_error_reports(&Refusing).expect_err("the delete fails");
        assert!(matches!(clear_error, AppError::Port(PortError::Store(_))));
    }

    /// The plain-text export carries every report's header and full text
    /// verbatim, and an empty list renders the header only.
    #[test]
    fn the_export_text_carries_each_report_verbatim() {
        let reports = order_reports(vec![
            file(
                "rust-panic-2000.txt",
                ERROR_KIND_RUST_PANIC,
                Some(2_000),
                "kind: rust-panic\nmessage: boom\n",
            ),
            file(
                "launch.log",
                ERROR_KIND_LAUNCH,
                Some(1_000),
                "1000 launch pid=1 version=0.1.19\n",
            ),
        ]);
        let text = error_reports_export_text(&reports);
        assert!(text.starts_with("# statsbiker error reports v1\n# reports 2\n"));
        assert!(text.contains("# --- report 1 of 2 ---"));
        assert!(text.contains("kind: rust-panic\nfile: rust-panic-2000.txt\ntimestamp: 2000\n"));
        assert!(text.contains("kind: rust-panic\nmessage: boom\n"));
        assert!(text.contains("kind: launch\nfile: launch.log\ntimestamp: 1000\n"));
        assert!(text.contains("1000 launch pid=1 version=0.1.19\n"));
        assert_eq!(
            error_reports_export_text(&[]),
            "# statsbiker error reports v1\n# reports 0\n"
        );
    }

    /// A truncation that lands inside a multi-byte character backs off to the
    /// character boundary instead of splitting it.
    #[test]
    fn the_truncation_never_splits_a_character() {
        // "aä" is 3 bytes: max_bytes 2 lands inside the two-byte 'ä'.
        assert_eq!(truncate_at_char_boundary("aä", 2), "a");
        assert_eq!(truncate_at_char_boundary("aä", 3), "aä");
        // A budget of zero answers the empty string, never a panic.
        assert_eq!(truncate_at_char_boundary("abc", 0), "");
        let oversized = "ä".repeat(MAX_ERROR_REPORT_BYTES / 2 + 5);
        let reports = order_reports(vec![file(
            "big.txt",
            ERROR_KIND_RUST_PANIC,
            Some(1),
            &oversized,
        )]);
        assert!(reports[0].text.len() <= MAX_ERROR_REPORT_BYTES);
        assert_eq!(reports[0].text.len() % 2, 0);
    }
}
