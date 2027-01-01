//! The error-report store behind `error_reports {}`, `clear_error_reports {}`
//! and `export_error_reports {}` (PLT-25, DSN-09).
//!
//! The Error reports screen has to open while `Startup::Failed` — the store
//! could not open, which is exactly when the operator needs to read what
//! killed the last launch. So these three commands do not go through the
//! shell's lane (that waits for the store): they hold the [`ErrorReportPort`]
//! the composition root built from `<app-data-dir>/errors` and read, clear and
//! export it directly. The domain use case (`sb_app::error_reports`) orders
//! and caps the list; the adapter (`sb_adapter_export::ErrorReports`) owns the
//! files; this struct is the one edge between them and the Tauri commands.
//!
//! Nothing is uploaded and no report carries a secret, a credential or a ride
//! datum: the writers on the Kotlin and Rust sides put only what the process
//! itself says into the file.

use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

use sb_ipc::{BootFailureDto, DiagnosticsReportDto, ErrorDto, ErrorReportsDto, error_reports_dto};
use sb_ports::{DocumentWritePort, ErrorReportPort};

use crate::error_hook::error_dir;

/// The managed state of the three error-report commands: the port over the
/// error-report directory, independent of the shell and the store.
#[derive(Clone)]
pub struct ErrorReportsState {
    port: Arc<dyn ErrorReportPort + Send + Sync>,
    /// The Android SAF document write (issue 671): the save dialog on the
    /// phone answers a `content://…` document URI, which the export writes
    /// through this port — the no-document-provider refusal elsewhere. Built
    /// here (and not in the shell) because the Error reports screen has to
    /// open while `Startup::Failed`.
    document_write: Arc<dyn DocumentWritePort + Send + Sync>,
}

impl ErrorReportsState {
    /// A state over `port` (`sb_adapter_export::ErrorReports` in production,
    /// an `sb_testkit::InMemoryErrorReports` in the tests) with the build's own
    /// document write.
    pub fn new(port: Arc<dyn ErrorReportPort + Send + Sync>) -> Self {
        Self {
            port,
            document_write: crate::wire::select_document_write(),
        }
    }

    /// A state over `port` with an injected document write: the tests drive a
    /// `content://…` export destination over an `sb_testkit::FakeDocumentWrite`.
    pub fn with_document_write(
        port: Arc<dyn ErrorReportPort + Send + Sync>,
        document_write: Arc<dyn DocumentWritePort + Send + Sync>,
    ) -> Self {
        Self {
            port,
            document_write,
        }
    }

    /// The production state of one resolved error-report directory.
    pub fn for_dir(dir: impl Into<std::path::PathBuf>) -> Self {
        Self::new(Arc::new(sb_adapter_export::ErrorReports::new(dir)))
    }

    /// A state over the error-report directory `setup` resolved for the hooks
    /// (`<app-data-dir>/errors`), or the empty adapter when the platform has
    /// no data directory. The commands then still answer (an empty list), so
    /// the Error reports screen opens on a failed start.
    pub fn from_resolved_dir() -> Self {
        match error_dir() {
            Some(dir) => Self::for_dir(dir),
            None => Self::new(Arc::new(sb_adapter_export::NoErrorReports)),
        }
    }

    /// `error_reports {}`: the reports newest first, at most ten and 256 KB of
    /// text (the same list the Diagnostics export carries as its `errors`
    /// entries). Read-only; nothing is uploaded.
    pub fn read(&self) -> Result<ErrorReportsDto, ErrorDto> {
        let reports =
            sb_app::error_reports(self.port.as_ref()).map_err(|error| app_error(&error))?;
        Ok(error_reports_dto(&reports))
    }

    /// `clear_error_reports {}`: delete every report on the explicit operator
    /// action and answer the list after the delete (an empty list).
    pub fn clear(&self) -> Result<ErrorReportsDto, ErrorDto> {
        sb_app::clear_error_reports(self.port.as_ref()).map_err(|error| app_error(&error))?;
        self.read()
    }

    /// `record_boot_failure { failure }`: one failed app-shell start leaves one
    /// error report (PLT-25, DSN-09) — `start-error-<epoch>.txt` carrying the
    /// error message, the action (the start read that did not answer or
    /// failed), the route, the version, the failure time and the boot phase
    /// trail, under the same ten-file / 256 KB cap as every other report. The
    /// report is the one the `error_reports` read and the diagnostics export
    /// carry; a start that finished calls nothing here. A port failure is a
    /// loud, non-retryable error (the shell's error state stays on screen).
    pub fn record_boot_failure(&self, failure: &BootFailureDto) -> Result<(), ErrorDto> {
        let host = crate::build_info::host_facts();
        let process = crate::build_info::process_facts();
        let startup = crate::build_info::startup_facts();
        let boot = boot_failure_from_dto(failure, &host, &process, startup.as_ref());
        let epoch = sb_adapter_export::error_reports::epoch_ms(SystemTime::now());
        sb_app::record_boot_failure(self.port.as_ref(), epoch, &boot)
            .map(|_| ())
            .map_err(|error| app_error(&error))
    }

    /// `export_error_reports { reportFileName, destinationPath }`: render one
    /// report (when `report_file_name` names one of the listed files) or all
    /// of them as one plain-text file and write it atomically to the path the
    /// operator chose in the save dialog. The answer is the written state
    /// (`DiagnosticsReportDto` with `format: "text"`), so the screen renders
    /// the same line the diagnostics export shows.
    pub fn export(
        &self,
        report_file_name: Option<&str>,
        destination_path: &str,
    ) -> Result<DiagnosticsReportDto, ErrorDto> {
        if destination_path.trim().is_empty() {
            return Err(message_error("the export destination path is empty"));
        }
        let reports =
            sb_app::error_reports(self.port.as_ref()).map_err(|error| app_error(&error))?;
        let selected: Vec<sb_app::ErrorReport> = match report_file_name {
            Some(name) => {
                let found: Vec<sb_app::ErrorReport> = reports
                    .into_iter()
                    .filter(|report| report.file_name == name)
                    .collect();
                if found.is_empty() {
                    return Err(message_error(format!(
                        "no error report named \"{name}\" is on this device"
                    )));
                }
                found
            }
            None => reports,
        };
        let rendered = sb_app::error_reports_export_text(&selected);
        let written = sb_adapter_export::write_export_file_via(
            Path::new(destination_path),
            rendered.as_bytes(),
            self.document_write.as_ref(),
        )
        .map_err(|error| {
            sb_ports::record_failure(
                sb_ports::FailureRecord::new(
                    sb_ports::FailureScope::Export,
                    sb_ports::FailureOperation::Write,
                    error.short_word(),
                )
                .detail(&error.to_string())
                .entity("error_report", report_file_name.unwrap_or(""))
                .command("export_error_reports"),
            );
            app_error(&sb_app::AppError::Port(error))
        })?;
        Ok(DiagnosticsReportDto {
            format: "text",
            file_name: written.file_name,
            byte_count: written.byte_count,
            place: written.place,
        })
    }
}

fn app_error(error: &sb_app::AppError) -> ErrorDto {
    crate::service::to_error(error)
}

/// Map the UI's failed-start payload onto the report model (issue 756): the
/// six UI fields, the five optional error-context fields and the host, build,
/// process and startup facts the shell edge read. Pure — the caller hands in
/// the facts so the mapping is tested with explicit inputs.
pub(crate) fn boot_failure_from_dto(
    failure: &BootFailureDto,
    host: &sb_app::HostFacts,
    process: &sb_app::ProcessFacts,
    startup: Option<&sb_app::StartupFacts>,
) -> sb_app::BootFailure {
    sb_app::BootFailure {
        message: failure.message.clone(),
        action: failure.action.clone(),
        route: failure.route.clone(),
        version: failure.version.clone(),
        time: failure.time.clone(),
        phases: failure
            .phases
            .iter()
            .map(|phase| sb_app::BootPhase {
                name: phase.name.clone(),
                at_ms: phase.at_ms,
            })
            .collect(),
        retryable: failure.retryable,
        reason: failure.reason.clone(),
        copy_key: failure.copy_key.clone(),
        boot_attempts: failure.boot_attempts,
        boot_elapsed_ms: failure.boot_elapsed_ms,
        host: Some(host.clone()),
        process: Some(process.clone()),
        startup: startup.cloned(),
    }
}

fn message_error(message: impl Into<String>) -> ErrorDto {
    ErrorDto {
        reason: None,
        copy_key: None,
        message: message.into(),
        retryable: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ipc::BootPhaseDto;
    use sb_ports::{ERROR_KIND_RUST_PANIC, ERROR_KIND_START_ERROR, ErrorReportFile};
    use sb_testkit::InMemoryErrorReports;

    fn empty_boot_dto() -> BootFailureDto {
        BootFailureDto {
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
        }
    }
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct TempDir(std::path::PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "sb-error-store-{tag}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("the temp dir is created");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn report(name: &str, timestamp: Option<u64>, text: &str) -> ErrorReportFile {
        ErrorReportFile {
            file_name: name.to_owned(),
            kind: ERROR_KIND_RUST_PANIC,
            timestamp_ms: timestamp,
            text: text.to_owned(),
        }
    }

    #[test]
    fn the_state_reads_and_clears_over_the_port_without_a_file_system() {
        let port = InMemoryErrorReports::new(vec![
            report("rust-panic-200.txt", Some(200), "newer"),
            report("rust-panic-100.txt", Some(100), "older"),
        ]);
        let state = ErrorReportsState::new(Arc::new(port.clone()));
        let answer = state.read().expect("the read answers");
        assert_eq!(answer.reports.len(), 2);
        assert_eq!(answer.reports[0].text, "newer");
        assert_eq!(answer.reports[0].timestamp_ms, Some(200));

        let after = state.clear().expect("the delete answers");
        assert!(after.reports.is_empty());
        assert_eq!(port.clear_calls(), 1);
    }

    #[test]
    fn the_state_exports_one_or_all_reports_to_the_chosen_path() {
        let temp = TempDir::new("export");
        let port = InMemoryErrorReports::new(vec![
            report(
                "rust-panic-200.txt",
                Some(200),
                "kind: rust-panic\nmessage: boom\n",
            ),
            report("error-100.txt", Some(100), "second report\n"),
        ]);
        let state = ErrorReportsState::new(Arc::new(port));

        // All reports as one text file.
        let all_path = temp.path().join("all-errors.txt");
        let answer = state
            .export(None, &all_path.to_string_lossy())
            .expect("the export writes");
        assert_eq!(answer.format, "text");
        assert_eq!(answer.file_name, "all-errors.txt");
        let text = std::fs::read_to_string(&all_path).expect("the export is readable");
        assert!(text.contains("# statsbiker error reports v1"));
        assert!(text.contains("message: boom"));
        assert!(text.contains("second report"));
        assert!(text.contains("rust-panic-200.txt"));
        assert_eq!(answer.byte_count as usize, text.len());

        // One named report only.
        let one_path = temp.path().join("one-error.txt");
        state
            .export(Some("error-100.txt"), &one_path.to_string_lossy())
            .expect("the single export writes");
        let one = std::fs::read_to_string(&one_path).expect("the export is readable");
        assert!(one.contains("second report"));
        assert!(!one.contains("message: boom"));

        // An unknown name, an empty path and a directory target are refusals.
        let unknown = state
            .export(Some("missing.txt"), &one_path.to_string_lossy())
            .expect_err("an unknown report is refused");
        assert!(unknown.message.contains("missing.txt"));
        assert!(!unknown.retryable);
        let empty = state
            .export(None, "   ")
            .expect_err("an empty path is refused");
        assert!(empty.message.contains("empty"));
        let directory = state
            .export(None, &temp.path().to_string_lossy())
            .expect_err("a directory target is refused");
        assert!(!directory.message.is_empty());
    }

    /// Issue 671: a `content://…` document URI the Android save dialog answers
    /// is written through the platform's document write — the exact URI and
    /// the rendered report bytes — and a build without a document provider
    /// refuses the URI instead of treating it as a filesystem path.
    #[test]
    fn the_state_export_writes_a_content_uri_through_the_document_write() {
        use sb_testkit::FakeDocumentWrite;

        let port = InMemoryErrorReports::new(vec![report(
            "rust-panic-200.txt",
            Some(200),
            "kind: rust-panic\nmessage: boom\n",
        )]);
        let documents = FakeDocumentWrite::accepting("statsbiker-errors-20261230-203150.txt");
        let state = ErrorReportsState::with_document_write(
            Arc::new(port.clone()),
            Arc::new(documents.clone()),
        );
        let uri = "content://com.android.providers.downloads.documents/document/msf%3A42";
        let answer = state.export(None, uri).expect("the document write answers");
        let calls = documents.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].uri, uri);
        assert!(
            String::from_utf8_lossy(&calls[0].bytes).contains("message: boom"),
            "the rendered report text reaches the provider"
        );
        assert_eq!(answer.file_name, "statsbiker-errors-20261230-203150.txt");
        assert_eq!(answer.place, uri);
        assert_eq!(answer.byte_count, calls[0].bytes.len() as u64);

        // No document provider on this build: the URI is refused, not written.
        let plain = ErrorReportsState::new(Arc::new(port));
        let refused = plain
            .export(None, uri)
            .expect_err("the content URI is refused");
        assert!(!refused.retryable);
        assert!(
            refused.message.contains("document URI"),
            "{}",
            refused.message
        );
    }

    /// PLT-25, DSN-09: a boot failure recorded through the store is the report
    /// the read answers (and the diagnostics export carries) — kind
    /// `start-error`, the pending read and the boot phase trail in its text —
    /// and a failing port stays a loud, non-retryable error.
    #[test]
    fn a_boot_failure_is_recorded_and_read_back_as_a_start_error_report() {
        let port = InMemoryErrorReports::new(vec![]);
        let state = ErrorReportsState::new(Arc::new(port.clone()));
        let failure = BootFailureDto {
            message: "the start did not finish within 20000 ms — capabilities did not answer"
                .to_owned(),
            action: "capabilities".to_owned(),
            route: "home".to_owned(),
            version: "0.1.25".to_owned(),
            time: "2026-12-29T10:58:06.370Z".to_owned(),
            phases: vec![
                BootPhaseDto {
                    name: "js-boot-entry".to_owned(),
                    at_ms: 420,
                },
                BootPhaseDto {
                    name: "capabilities asked".to_owned(),
                    at_ms: 440,
                },
                BootPhaseDto {
                    name: "deadline-fired".to_owned(),
                    at_ms: 20_440,
                },
            ],

            ..empty_boot_dto()
        };
        state
            .record_boot_failure(&failure)
            .expect("the failed start records");
        assert_eq!(port.write_calls(), 1);

        let answer = state.read().expect("the read answers");
        assert_eq!(answer.reports.len(), 1);
        assert_eq!(answer.reports[0].kind, ERROR_KIND_START_ERROR);
        assert!(answer.reports[0].file_name.starts_with("start-error-"));
        assert!(answer.reports[0].text.contains("action: capabilities\n"));
        assert!(answer.reports[0].text.contains("  js-boot-entry: 420 ms\n"));
        assert!(
            answer.reports[0]
                .text
                .contains("  capabilities asked: 440 ms\n")
        );
        assert!(
            answer.reports[0]
                .text
                .contains("  deadline-fired: 20440 ms\n")
        );

        port.set_failing(true);
        let error = state
            .record_boot_failure(&failure)
            .expect_err("the write fails");
        assert!(error.message.contains("unreadable"));
        assert!(!error.retryable);
    }

    #[test]
    fn the_resolved_state_is_the_empty_adapter_without_a_data_directory() {
        // No test sets the hook's error directory: the fallback reads empty.
        assert!(error_dir().is_none());
        let state = ErrorReportsState::from_resolved_dir();
        assert!(state.read().expect("the read answers").reports.is_empty());
        assert!(
            state
                .clear()
                .expect("the delete answers")
                .reports
                .is_empty()
        );
    }

    /// A failing port is a loud, non-retryable error on all three calls,
    /// never an empty answer or a silent success.
    #[test]
    fn a_failing_port_is_a_loud_error_on_read_clear_and_export() {
        let port = InMemoryErrorReports::new(vec![report("a.txt", Some(1), "text")]);
        port.set_failing(true);
        let state = ErrorReportsState::new(Arc::new(port.clone()));
        let read = state.read().expect_err("the read fails");
        assert!(read.message.contains("unreadable"));
        assert!(!read.retryable);
        let clear = state.clear().expect_err("the clear fails");
        assert!(clear.message.contains("unreadable"));
        assert!(!clear.retryable);
        let export = state
            .export(None, "/tmp/sb-error-store-never-written.txt")
            .expect_err("the export fails");
        assert!(export.message.contains("unreadable"));
    }

    /// Issue 756: the mapping from the UI payload and the shell-edge facts to
    /// the report model is pure and explicit — the five error-context fields
    /// and the host/build/process/startup facts land unchanged.
    #[test]
    fn issue756_the_boot_failure_mapping_carries_the_context_and_shell_facts() {
        let dto = BootFailureDto {
            message: "the store is still opening — another StatsBiker window may be using it"
                .to_owned(),
            action: "capabilities".to_owned(),
            route: "home".to_owned(),
            version: "0.1.31".to_owned(),
            time: "2027-01-01T14:15:08.968Z".to_owned(),
            phases: vec![BootPhaseDto {
                name: "js-boot-entry".to_owned(),
                at_ms: 123,
            }],
            retryable: Some(true),
            reason: Some("storeStillOpening".to_owned()),
            copy_key: Some("app.error.stillOpening".to_owned()),
            boot_attempts: Some(4),
            boot_elapsed_ms: Some(24_890),
        };
        let host = sb_app::HostFacts {
            shell: "phone".to_owned(),
            os: "android".to_owned(),
            os_release: "Android 15 (API 35)".to_owned(),
            arch: "aarch64".to_owned(),
            device_model: "Pixel 9".to_owned(),
            build_commit: "5d7b9b93".to_owned(),
        };
        let process = sb_app::ProcessFacts {
            pid: 12_345,
            uptime_ms: 341_000,
        };
        let startup = sb_app::StartupFacts {
            state: "opening".to_owned(),
            stage: "store-lock-wait".to_owned(),
            elapsed_ms: 19_820,
            stages: vec![
                sb_app::StartupStage {
                    name: "worker-started".to_owned(),
                    at_ms: 0,
                },
                sb_app::StartupStage {
                    name: "store-lock-wait".to_owned(),
                    at_ms: 2,
                },
            ],
        };
        let mapped = boot_failure_from_dto(&dto, &host, &process, Some(&startup));
        assert_eq!(mapped.message, dto.message);
        assert_eq!(mapped.action, "capabilities");
        assert_eq!(mapped.retryable, Some(true));
        assert_eq!(mapped.reason.as_deref(), Some("storeStillOpening"));
        assert_eq!(mapped.copy_key.as_deref(), Some("app.error.stillOpening"));
        assert_eq!(mapped.boot_attempts, Some(4));
        assert_eq!(mapped.boot_elapsed_ms, Some(24_890));
        assert_eq!(mapped.host.as_ref(), Some(&host));
        assert_eq!(mapped.process.as_ref(), Some(&process));
        assert_eq!(mapped.startup.as_ref(), Some(&startup));
        assert_eq!(mapped.phases.len(), 1);

        // Without a shell start the startup group is absent and the text
        // carries no start line.
        let no_start = boot_failure_from_dto(&dto, &host, &process, None);
        assert_eq!(no_start.startup, None);
        let text = sb_app::boot_failure_report(1_798_812_908_977, &no_start);
        assert!(!text.contains("startState:"));
        assert!(text.contains("shell: phone\n"));
    }

    /// Issue 756: a boot failure recorded on the live path carries the shell's
    /// own platform, build and process facts and the startup state line, and
    /// none of those lines carries a path.
    #[test]
    fn issue756_the_recorded_report_carries_shell_facts_and_no_path() {
        let port = InMemoryErrorReports::new(vec![]);
        let state = ErrorReportsState::new(Arc::new(port));
        let failure = BootFailureDto {
            message: "the store is still opening — another StatsBiker window may be using it"
                .to_owned(),
            action: "capabilities".to_owned(),
            route: "home".to_owned(),
            version: "0.1.31".to_owned(),
            time: "2027-01-01T14:15:08.968Z".to_owned(),
            phases: vec![],
            ..empty_boot_dto()
        };
        state
            .record_boot_failure(&failure)
            .expect("the failure records");
        let answer = state.read().expect("the read answers");
        let text = &answer.reports[0].text;
        for line_start in [
            "shell: ",
            "os: ",
            "osRelease: ",
            "arch: ",
            "buildCommit: ",
            "pid: ",
            "processUptimeMs: ",
        ] {
            let line = text
                .lines()
                .find(|line| line.starts_with(line_start))
                .unwrap_or_else(|| panic!("missing {line_start} line in:\n{text}"));
            // The OS release word can name a distribution ("Debian GNU/Linux"),
            // so only a filesystem path is refused there; the other lines carry
            // fixed words, numbers or a commit sha and no slash at all.
            if text_contains_path_like(line) {
                panic!("a path in {line_start}: {line}");
            }
            if line_start != "osRelease: " {
                assert!(!line.contains('/'), "no path in {line_start}: {line}");
            }
        }
        // The shell's own facts are non-empty words.
        assert!(text.contains("os: "));
        assert!(!text.contains("os: \n"), "the OS word is present");
        assert!(!text.contains("arch: \n"), "the arch word is present");
        assert!(!text.contains("pid: \n"), "the pid is present");
        assert!(
            !text.contains("buildCommit: \n"),
            "the commit word is present"
        );
    }

    /// A filesystem path looks like an absolute path token (`/x`, `/home/...`)
    /// or a `~/` prefix — never the distribution name in an OS release word.
    fn text_contains_path_like(line: &str) -> bool {
        let value = line.split_once(':').map(|(_, value)| value).unwrap_or(line);
        value
            .split_whitespace()
            .any(|word| word.starts_with('/') || word.starts_with("~/"))
    }

    /// Issue 781: a failed error-report export records one export failure
    /// entry naming the report file and the `export_error_reports` command.
    #[test]
    fn issue781_a_failed_export_records_one_export_failure() {
        let temp = TempDir::new("export-failure");
        let port = InMemoryErrorReports::new(vec![report("rust-panic-1.txt", Some(100), "boom")]);
        let state = ErrorReportsState::with_document_write(
            Arc::new(port),
            Arc::new(sb_testkit::FakeDocumentWrite::accepting("out.txt")),
        );
        let destination = temp.path().join("missing").join("out.txt");
        let _ = state
            .export(
                Some("rust-panic-1.txt"),
                destination.to_str().expect("the path is UTF-8"),
            )
            .expect_err("a missing directory is refused");
        let recorded = sb_ports::failure_snapshot();
        assert!(
            recorded.iter().any(|entry| {
                entry.scope == sb_ports::FailureScope::Export
                    && entry.operation == sb_ports::FailureOperation::Write
                    && entry.error_class == "export write"
                    && entry.detail.starts_with("could not write the export file:")
                    && entry.detail.contains("<path>")
                    && entry.entity_kind == "error_report"
                    && entry.entity_id == "rust-panic-1.txt"
                    && entry.command == "export_error_reports"
            }),
            "the export failure is in the ring: {recorded:?}"
        );
    }
}
