//! The error-report read, failed-start and delete use cases (PLT-25, DSN-09
//! diagnostics error-report surface).
//!
//! The app's crash capturers write into `<data-dir>/errors/`; this is the
//! inside of the hexagon that reads them back for the Diagnostics screen and
//! the report export, records one report for a failed app-shell start, and
//! deletes them on the explicit operator action. It knows no path and no file
//! system: [`ErrorReportPort`] answers, writes and deletes the files, this
//! module orders them newest first, caps the answer, formats the failed-start
//! report and hands the view-shaped [`ErrorReport`] rows on.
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
//! * **Failed start.** A `boot()` that ends in the error state (the start read
//!   that did not answer or failed) leaves one `start-error-<epoch>.txt`
//!   report: what the error said, the action (the pending read), the route,
//!   the version, the time and the boot phase trail ([`boot_failure_report`]).
//!   A start that finished writes nothing.
//! * **Delete.** An explicit action clears the directory; the read after it
//!   answers empty.

use sb_ports::{ERROR_KIND_START_ERROR, ErrorReportFile, ErrorReportPort};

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

/// One phase mark of the app shell's boot trail: the phase name (`js-boot-entry`,
/// `core-ready`, `capabilities asked`, …) and the monotonic milliseconds the
/// shared UI clock (`performance.now()`) read when the phase happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootPhase {
    pub name: String,
    pub at_ms: u64,
}

/// The failed start the app shell's `boot()` landed in (PLT-25, DSN-09): what
/// the error said, the action (the start read that did not answer or failed),
/// the route, the version, the failure time and the boot phase trail, plus the
/// optional error context the UI received (retryable, reason, copy key, boot
/// attempts, boot elapsed) and the host/build/process/startup facts the shell
/// edge read (issue 756). No path, no secret, no ride data — what the process
/// itself says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootFailure {
    pub message: String,
    pub action: String,
    pub route: String,
    pub version: String,
    pub time: String,
    pub phases: Vec<BootPhase>,
    pub retryable: Option<bool>,
    pub reason: Option<String>,
    pub copy_key: Option<String>,
    pub boot_attempts: Option<u32>,
    pub boot_elapsed_ms: Option<u64>,
    pub host: Option<crate::diagnostics::HostFacts>,
    pub process: Option<crate::diagnostics::ProcessFacts>,
    pub startup: Option<crate::diagnostics::StartupFacts>,
}

/// Collapse a field onto one line so a value can never forge a report line of
/// its own: every control character becomes a space, whitespace runs collapse.
fn one_line(value: &str) -> String {
    value
        .chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The text of one failed-start report (`start-error-<epoch>.txt`, PLT-25,
/// DSN-09): the error message, the action (the pending read), the route, the
/// version, the failure time and — when the trail recorded any — the boot
/// phases, one per line, in monotonic ms of the UI clock.
pub fn boot_failure_report(epoch_ms: u64, failure: &BootFailure) -> String {
    let mut out = format!(
        "kind: {ERROR_KIND_START_ERROR}\ntimestamp: {epoch_ms}\nmessage: {}\n\
         action: {}\nroute: {}\nversion: {}\ntime: {}\n",
        one_line(&failure.message),
        one_line(&failure.action),
        one_line(&failure.route),
        one_line(&failure.version),
        one_line(&failure.time)
    );
    if let Some(retryable) = failure.retryable {
        out.push_str(&format!("retryable: {retryable}\n"));
    }
    if let Some(reason) = &failure.reason {
        out.push_str(&format!("reason: {}\n", one_line(reason)));
    }
    if let Some(copy_key) = &failure.copy_key {
        out.push_str(&format!("copyKey: {}\n", one_line(copy_key)));
    }
    if let Some(attempts) = failure.boot_attempts {
        out.push_str(&format!("bootAttempts: {attempts}\n"));
    }
    if let Some(elapsed_ms) = failure.boot_elapsed_ms {
        out.push_str(&format!("bootElapsedMs: {elapsed_ms}\n"));
    }
    if let Some(host) = &failure.host {
        out.push_str(&format!(
            "shell: {}\nos: {}\nosRelease: {}\narch: {}\ndeviceModel: {}\nbuildCommit: {}\n",
            one_line(&host.shell),
            one_line(&host.os),
            one_line(&host.os_release),
            one_line(&host.arch),
            one_line(&host.device_model),
            one_line(&host.build_commit)
        ));
    }
    if let Some(process) = &failure.process {
        out.push_str(&format!(
            "pid: {}\nprocessUptimeMs: {}\n",
            process.pid, process.uptime_ms
        ));
    }
    if let Some(startup) = &failure.startup {
        out.push_str(&format!(
            "startState: {}\nstartStage: {}\nstartElapsedMs: {}\n",
            one_line(&startup.state),
            one_line(&startup.stage),
            startup.elapsed_ms
        ));
        if !startup.stages.is_empty() {
            out.push_str("startStages:\n");
            for stage in &startup.stages {
                out.push_str(&format!(
                    "  {}: {} ms\n",
                    one_line(&stage.name),
                    stage.at_ms
                ));
            }
        }
    }
    if !failure.phases.is_empty() {
        out.push_str("phases:\n");
        for phase in &failure.phases {
            out.push_str(&format!(
                "  {}: {} ms\n",
                one_line(&phase.name),
                phase.at_ms
            ));
        }
    }
    out
}

/// Record one failed app-shell start as an error report (PLT-25, DSN-09):
/// format [`boot_failure_report`] and write it through the port as
/// `start-error-<epoch_ms>.txt`, so the Error reports screen and the
/// Diagnostics export carry the very same report. Answers the file's name. A
/// start that finished calls nothing here.
pub fn record_boot_failure(
    port: &dyn ErrorReportPort,
    epoch_ms: u64,
    failure: &BootFailure,
) -> Result<String, AppError> {
    let text = boot_failure_report(epoch_ms, failure);
    port.write_report(ERROR_KIND_START_ERROR, epoch_ms, &text)
        .map_err(AppError::Port)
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
    use sb_ports::{
        ERROR_KIND_ANDROID, ERROR_KIND_LAUNCH, ERROR_KIND_RUST_PANIC, ERROR_KIND_START_ERROR,
        PortError,
    };
    use sb_testkit::InMemoryErrorReports;

    fn bare_boot() -> BootFailure {
        BootFailure {
            message: String::new(),
            action: String::new(),
            route: String::new(),
            version: String::new(),
            time: String::new(),
            phases: Vec::new(),
            retryable: None,
            reason: None,
            copy_key: None,
            boot_attempts: None,
            boot_elapsed_ms: None,
            host: None,
            process: None,
            startup: None,
        }
    }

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

        fn write_report(
            &self,
            _stem: &str,
            _epoch_ms: u64,
            _text: &str,
        ) -> Result<String, PortError> {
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

    /// PLT-25, DSN-09: one failed app-shell start leaves one report. The text
    /// names the pending read (the action) beside the error message, the
    /// route, the version, the time and the boot phase trail, and reads as
    /// kind `start-error`; without a trail there is no phases block.
    #[test]
    fn plt25_a_boot_failure_report_names_the_pending_read_and_carries_the_phases() {
        let failure = BootFailure {
            message: "the start did not finish within 20000 ms — capabilities did not answer"
                .to_owned(),
            action: "capabilities".to_owned(),
            route: "home".to_owned(),
            version: "0.1.25".to_owned(),
            time: "2026-12-29T10:58:06.370Z".to_owned(),
            phases: vec![
                BootPhase {
                    name: "js-boot-entry".to_owned(),
                    at_ms: 420,
                },
                BootPhase {
                    name: "capabilities asked".to_owned(),
                    at_ms: 440,
                },
                BootPhase {
                    name: "deadline-fired".to_owned(),
                    at_ms: 20_440,
                },
            ],

            ..bare_boot()
        };
        let expected = [
            "kind: start-error",
            "timestamp: 1798544286370",
            "message: the start did not finish within 20000 ms — capabilities did not answer",
            "action: capabilities",
            "route: home",
            "version: 0.1.25",
            "time: 2026-12-29T10:58:06.370Z",
            "phases:",
            "  js-boot-entry: 420 ms",
            "  capabilities asked: 440 ms",
            "  deadline-fired: 20440 ms",
            "",
        ]
        .join("\n");
        assert_eq!(boot_failure_report(1_798_544_286_370, &failure), expected);

        let bare = BootFailure {
            phases: Vec::new(),
            ..failure
        };
        let text = boot_failure_report(2, &bare);
        assert!(text.ends_with("time: 2026-12-29T10:58:06.370Z\n"));
        assert!(!text.contains("phases:"));
    }

    /// PLT-25, DSN-09: the recorded failed start is the report the Error
    /// reports read and the diagnostics export carry — newest first, kind
    /// `start-error`, the same text verbatim, one file per failure. A port
    /// failure is a loud error, never an empty success.
    #[test]
    fn plt25_a_recorded_boot_failure_is_the_report_the_read_and_export_carry() {
        let port = InMemoryErrorReports::new(vec![file(
            "launch.log",
            ERROR_KIND_LAUNCH,
            Some(1_000),
            "1000 launch pid=1 version=0.1.25\n",
        )]);
        let failure = BootFailure {
            message: "the start did not finish within 20000 ms — capabilities did not answer"
                .to_owned(),
            action: "capabilities".to_owned(),
            route: "home".to_owned(),
            version: "0.1.25".to_owned(),
            time: "2026-12-29T10:58:06.370Z".to_owned(),
            phases: vec![
                BootPhase {
                    name: "js-boot-entry".to_owned(),
                    at_ms: 420,
                },
                BootPhase {
                    name: "capabilities asked".to_owned(),
                    at_ms: 440,
                },
                BootPhase {
                    name: "deadline-fired".to_owned(),
                    at_ms: 20_440,
                },
            ],

            ..bare_boot()
        };
        let name = record_boot_failure(&port, 1_798_544_286_370, &failure)
            .expect("the failed start is recorded");
        assert_eq!(name, "start-error-1798544286370.txt");
        assert_eq!(port.write_calls(), 1);

        let reports = error_reports(&port).expect("the read answers");
        assert_eq!(reports[0].file_name, "start-error-1798544286370.txt");
        assert_eq!(reports[0].kind, ERROR_KIND_START_ERROR);
        assert_eq!(reports[0].timestamp_ms, Some(1_798_544_286_370));
        assert_eq!(
            reports[0].text,
            boot_failure_report(1_798_544_286_370, &failure)
        );
        assert_eq!(reports[1].file_name, "launch.log");

        let export = error_reports_export_text(&reports);
        assert!(export.contains(
            "kind: start-error\nfile: start-error-1798544286370.txt\n\
             timestamp: 1798544286370\n"
        ));
        assert!(export.contains("action: capabilities\n"));
        assert!(export.contains("capabilities asked: 440 ms\n"));

        port.set_failing(true);
        let error = record_boot_failure(&port, 1, &failure).expect_err("the write fails");
        assert!(matches!(error, AppError::Port(PortError::Store(_))));
    }

    /// PLT-25, DSN-09: a value carrying a newline cannot forge a report line
    /// of its own — every single-line field collapses onto its own line.
    #[test]
    fn plt25_a_boot_failure_field_cannot_forge_a_report_line() {
        let failure = BootFailure {
            message: "first line\nkind: rust-panic\r\nsecond\tline".to_owned(),
            action: "capabilities\nroute: home".to_owned(),
            route: "home".to_owned(),
            version: "0.1.25".to_owned(),
            time: "2026-12-29T10:58:06.370Z".to_owned(),
            phases: vec![BootPhase {
                name: "capabilities\tasked\nx".to_owned(),
                at_ms: 5,
            }],

            ..bare_boot()
        };
        let text = boot_failure_report(7, &failure);
        assert_eq!(
            text.lines()
                .filter(|line| line.starts_with("kind: "))
                .count(),
            1
        );
        assert!(text.contains("message: first line kind: rust-panic second line\n"));
        assert!(text.contains("action: capabilities route: home\n"));
        assert!(text.contains("\n  capabilities asked x: 5 ms\n"));
        assert!(text.starts_with("kind: start-error\ntimestamp: 7\n"));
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

    /// Issue 756: the failed-start report carries the error context and the
    /// host, build, process and startup facts in the fixed line order, every
    /// value through `one_line`, before the phases block.
    #[test]
    fn issue756_the_boot_failure_report_carries_context_platform_process_and_startup() {
        let failure = BootFailure {
            message: "the store is still opening — another StatsBiker window may be using it"
                .to_owned(),
            action: "capabilities".to_owned(),
            route: "home".to_owned(),
            version: "0.1.31".to_owned(),
            time: "2027-01-01T14:15:08.968Z".to_owned(),
            phases: vec![BootPhase {
                name: "capabilities failed".to_owned(),
                at_ms: 2_633,
            }],
            retryable: Some(true),
            reason: Some("storeStillOpening".to_owned()),
            copy_key: Some("app.error.stillOpening".to_owned()),
            boot_attempts: Some(4),
            boot_elapsed_ms: Some(24_890),
            host: Some(crate::diagnostics::HostFacts {
                shell: "phone".to_owned(),
                os: "android".to_owned(),
                os_release: "Android 15 (API 35)".to_owned(),
                arch: "aarch64".to_owned(),
                device_model: "Pixel 9".to_owned(),
                build_commit: "5d7b9b93".to_owned(),
            }),
            process: Some(crate::diagnostics::ProcessFacts {
                pid: 12_345,
                uptime_ms: 341_000,
            }),
            startup: Some(crate::diagnostics::StartupFacts {
                state: "opening".to_owned(),
                stage: "store-lock-wait".to_owned(),
                elapsed_ms: 19_820,
                stages: vec![
                    crate::diagnostics::StartupStage {
                        name: "worker-started".to_owned(),
                        at_ms: 0,
                    },
                    crate::diagnostics::StartupStage {
                        name: "store-lock-wait".to_owned(),
                        at_ms: 2,
                    },
                ],
            }),
        };
        let expected = [
            "kind: start-error",
            "timestamp: 1798812908977",
            "message: the store is still opening — another StatsBiker window may be using it",
            "action: capabilities",
            "route: home",
            "version: 0.1.31",
            "time: 2027-01-01T14:15:08.968Z",
            "retryable: true",
            "reason: storeStillOpening",
            "copyKey: app.error.stillOpening",
            "bootAttempts: 4",
            "bootElapsedMs: 24890",
            "shell: phone",
            "os: android",
            "osRelease: Android 15 (API 35)",
            "arch: aarch64",
            "deviceModel: Pixel 9",
            "buildCommit: 5d7b9b93",
            "pid: 12345",
            "processUptimeMs: 341000",
            "startState: opening",
            "startStage: store-lock-wait",
            "startElapsedMs: 19820",
            "startStages:",
            "  worker-started: 0 ms",
            "  store-lock-wait: 2 ms",
            "phases:",
            "  capabilities failed: 2633 ms",
            "",
        ]
        .join("\n");
        assert_eq!(boot_failure_report(1_798_812_908_977, &failure), expected);

        // A startup with no trail omits the startStages block; a startup
        // absent omits all four start lines.
        let no_trail = BootFailure {
            startup: Some(crate::diagnostics::StartupFacts {
                state: "ready".to_owned(),
                stage: "shell-ready".to_owned(),
                elapsed_ms: 5,
                stages: Vec::new(),
            }),
            ..failure.clone()
        };
        let text = boot_failure_report(1, &no_trail);
        assert!(!text.contains("startStages:"));
        assert!(text.contains("startStage: shell-ready\n"));
        let no_startup = BootFailure {
            startup: None,
            ..failure
        };
        let text = boot_failure_report(1, &no_startup);
        assert!(!text.contains("startState:"));
        assert!(!text.contains("startStage:"));
    }

    /// Issue 756: the new free-text fields collapse onto one line too — a
    /// reason, copy key or device model cannot forge a report line.
    #[test]
    fn issue756_the_new_context_fields_cannot_forge_a_report_line() {
        let failure = BootFailure {
            message: "boom".to_owned(),
            action: "capabilities".to_owned(),
            route: "home".to_owned(),
            version: "0.1.31".to_owned(),
            time: "2027-01-01T14:15:08.968Z".to_owned(),
            phases: Vec::new(),
            retryable: Some(true),
            reason: Some("storeStillOpening\nreason: forged".to_owned()),
            copy_key: Some("app.error.stillOpening\r\ncopyKey: forged".to_owned()),
            boot_attempts: Some(1),
            boot_elapsed_ms: Some(2),
            host: Some(crate::diagnostics::HostFacts {
                shell: "phone".to_owned(),
                os: "android".to_owned(),
                os_release: "Android 15\nos: forged".to_owned(),
                arch: "aarch64".to_owned(),
                device_model: "Pixel 9\nshell: forged".to_owned(),
                build_commit: "abc".to_owned(),
            }),
            process: None,
            startup: None,
        };
        let text = boot_failure_report(7, &failure);
        assert_eq!(
            text.lines()
                .filter(|line| line.starts_with("reason: "))
                .count(),
            1
        );
        assert_eq!(
            text.lines()
                .filter(|line| line.starts_with("copyKey: "))
                .count(),
            1
        );
        assert_eq!(
            text.lines()
                .filter(|line| line.starts_with("shell: "))
                .count(),
            1
        );
        assert!(text.contains("reason: storeStillOpening reason: forged\n"));
        assert!(text.contains("copyKey: app.error.stillOpening copyKey: forged\n"));
        assert!(text.contains("deviceModel: Pixel 9 shell: forged\n"));
        assert!(text.contains("osRelease: Android 15 os: forged\n"));
    }
}
