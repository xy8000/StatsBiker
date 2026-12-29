//! The error-report files (PLT-25, DSN-09 diagnostics error-report surface).
//!
//! One directory, `<data-dir>/errors/`, is where every writer lands what
//! killed the app before the first frame:
//!
//! * `launch.log` — the Kotlin `SbApplication` breadcrumb, one line per
//!   process start (`<epoch-ms> launch pid=<pid> version=<versionName>`);
//! * `android-<epoch>-<thread>.txt` — the Kotlin default uncaught-exception
//!   handler (exception, stack, model, API level, ABIs, page size, version);
//! * `kotlin-init-<epoch>.txt` — a `MainActivity.onCreate` death
//!   (`UnsatisfiedLinkError`/dlopen) written before the rethrow;
//! * `rust-panic-<epoch>.txt` — the Rust panic hook of
//!   `sb_shell_core::run` (thread, location, message, backtrace);
//! * `start-error-<epoch>.txt` — the `Err` path of `sb_shell_core::run`
//!   ("StatsBiker could not start: …") and the app shell's failed start
//!   (`boot()`'s error state: the pending read, action, route, version, time
//!   and the boot phase trail).
//!
//! This module is the one place that owns that layout: the writer helpers
//! (used by the Kotlin mirror's Rust counterparts — the panic hook and the
//! start-error path), the [`ErrorReports`] reader/deleter behind
//! [`ErrorReportPort`], and the directory cap (at most
//! [`MAX_REPORT_FILES`] files and [`MAX_REPORT_BYTES`] bytes in total, the
//! oldest deleted first). Nothing is uploaded and no report carries a
//! credential or ride data: a report holds what the process itself says.
//!
//! The Kotlin writer (`SbApplication.kt`/`CrashFiles.kt` under
//! `apps/phone/src-tauri/gen/android`) mirrors the same constants and the
//! same prune rule, because the Java layer cannot call into this crate before
//! the native library is loaded.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use sb_ports::{
    ERROR_KIND_ANDROID, ERROR_KIND_KOTLIN_INIT, ERROR_KIND_LAUNCH, ERROR_KIND_REPORT,
    ERROR_KIND_RUST_PANIC, ERROR_KIND_START_ERROR, ErrorReportFile, ErrorReportPort, PortError,
};

/// The directory name inside the app data directory (`<data-dir>/errors/`).
pub const ERROR_DIR_NAME: &str = "errors";
/// The Kotlin launch breadcrumb's file name.
pub const LAUNCH_LOG_NAME: &str = "launch.log";
/// At most this many files stay in the error-report directory; the oldest go first.
pub const MAX_REPORT_FILES: usize = 10;
/// At most this many bytes stay in the error-report directory in total; the oldest
/// go first.
pub const MAX_REPORT_BYTES: u64 = 256 * 1024;
/// The most text one report read answers (the directory cap makes this the
/// same 256 KB, so a healthy directory is never truncated).
pub const MAX_REPORT_TEXT_BYTES: usize = 256 * 1024;

/// The epoch milliseconds of `now` (never panics: a clock before the epoch
/// answers 0).
pub fn epoch_ms(now: SystemTime) -> u64 {
    now.duration_since(UNIX_EPOCH)
        .map(|elapsed| u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

/// The text of one Rust panic report (`rust-panic-<epoch>.txt`): the thread,
/// the panic location, the message and — when `RUST_BACKTRACE` is set — the
/// captured backtrace.
pub fn rust_panic_report(
    epoch: u64,
    thread: &str,
    location: &str,
    message: &str,
    backtrace: Option<&str>,
) -> String {
    let mut out = format!(
        "kind: {ERROR_KIND_RUST_PANIC}\ntimestamp: {epoch}\nthread: {thread}\n\
         location: {location}\nmessage: {message}\n"
    );
    if let Some(backtrace) = backtrace {
        out.push_str("backtrace:\n");
        out.push_str(backtrace);
        if !backtrace.ends_with('\n') {
            out.push('\n');
        }
    }
    out
}

/// The text of a `run()` start-error report (`start-error-<epoch>.txt`):
/// the same sentence the shell prints before `exit(1)`.
pub fn start_error_report(epoch: u64, error: &str) -> String {
    format!(
        "kind: {ERROR_KIND_START_ERROR}\ntimestamp: {epoch}\n\
         message: StatsBiker could not start: {error}\n"
    )
}

/// The text of one failed connect, scan or pair report
/// (`device-failure-<epoch>.txt`, F3): the device, the vocabulary's reason
/// word and the adapter's own OS text. This report is the one place that text
/// is kept, so a failure stays explainable without a terminal (PLT-25) while
/// the athlete reads the reason sentence only.
pub fn device_failure_report(epoch: u64, device: &str, reason: &str, detail: &str) -> String {
    format!(
        "kind: {ERROR_KIND_REPORT}\ntimestamp: {epoch}\ndevice: {device}\n\
         reason: {reason}\ndetail: {detail}\n"
    )
}

/// Write `<stem>.txt` holding `text` into `dir` and prune the directory to
/// the cap ([`MAX_REPORT_FILES`] files and [`MAX_REPORT_BYTES`] bytes, oldest
/// deleted first). Creates the directory when it does not exist yet.
pub fn write_report(dir: &Path, file_stem: &str, text: &str) -> Result<PathBuf, PortError> {
    fs::create_dir_all(dir).map_err(|error| write_error(dir, &error))?;
    let path = dir.join(format!("{file_stem}.txt"));
    fs::write(&path, text.as_bytes()).map_err(|error| write_error(&path, &error))?;
    prune(dir);
    Ok(path)
}

/// Write `<kind>-<epoch_ms>.txt` into `dir` (the writer shared by the panic
/// hook and the start-error path).
pub fn write_timestamped_report(
    dir: &Path,
    stem: &str,
    epoch: u64,
    text: &str,
) -> Result<PathBuf, PortError> {
    write_report(dir, &format!("{stem}-{epoch}"), text)
}

/// The launch breadcrumb line of one process start (PLT-25): `<epoch-ms>
/// launch pid=<pid> version=<version>` — the very line the phone's Kotlin
/// `SbApplication.onCreate` appends (`ErrorFiles.launchBreadcrumb`), so a
/// process that started is in the file whoever wrote the line.
pub fn launch_breadcrumb_line(epoch: u64, pid: u32, version: &str) -> String {
    format!("{epoch} launch pid={pid} version={version}\n")
}

/// The pid a well-formed launch breadcrumb line names, or `None` for any other
/// line (`<epoch-ms> launch pid=<pid> version=<version>`).
fn launch_breadcrumb_pid(line: &str) -> Option<u32> {
    let mut words = line.split_whitespace();
    if parse_epoch(words.next()?).is_none() {
        return None;
    }
    if words.next() != Some("launch") {
        return None;
    }
    words.next()?.strip_prefix("pid=")?.parse().ok()
}

/// Whether `existing` (the current text of `launch.log`) still lacks the start
/// line of the process `pid`: true when no line names that pid.
pub fn launch_breadcrumb_missing(existing: &str, pid: u32) -> bool {
    !existing
        .lines()
        .any(|line| launch_breadcrumb_pid(line) == Some(pid))
}

/// Append this process's launch breadcrumb line to `dir/launch.log` when the
/// file does not already carry it (PLT-25, issue 563: one line per process
/// start). The phone's Kotlin `SbApplication.onCreate` line is the earliest
/// one; this is the shared shell's own stop-gap for a process whose Kotlin
/// line never landed, and the laptop's only launch line (both platforms share
/// the shell). Answers whether a line was written: `false` when the pid is
/// already there (a second call of the same process) or when the directory
/// holds the line. Appends to the file rather than rewriting it, so a line
/// another writer added in between stays; the directory cap is applied after.
pub fn ensure_launch_breadcrumb(
    dir: &Path,
    epoch: u64,
    pid: u32,
    version: &str,
) -> Result<bool, PortError> {
    fs::create_dir_all(dir).map_err(|error| write_error(dir, &error))?;
    let path = dir.join(LAUNCH_LOG_NAME);
    let existing = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(read_error(&path, &error)),
    };
    if !launch_breadcrumb_missing(&existing, pid) {
        return Ok(false);
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|error| write_error(&path, &error))?;
    let separator = if existing.is_empty() || existing.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    let line = launch_breadcrumb_line(epoch, pid, version);
    file.write_all(separator.as_bytes())
        .and_then(|()| file.write_all(line.as_bytes()))
        .map_err(|error| write_error(&path, &error))?;
    prune(dir);
    Ok(true)
}

/// Prune `dir` to at most [`MAX_REPORT_FILES`] files and [`MAX_REPORT_BYTES`]
/// bytes, deleting the oldest (by modification time, then name) first.
/// Best effort: the writer must never fail because a prune could not delete a
/// file, and a missing directory is a no-op.
pub fn prune(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(PathBuf, u64, SystemTime, String)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        let modified = metadata.modified().unwrap_or(UNIX_EPOCH);
        let name = entry.file_name().to_string_lossy().into_owned();
        files.push((path, metadata.len(), modified, name));
    }
    files.sort_by(|left, right| left.2.cmp(&right.2).then_with(|| left.3.cmp(&right.3)));
    let mut total: u64 = files.iter().map(|(_, len, _, _)| *len).sum();
    let mut remaining = files.len();
    for (path, len, _, _) in &files {
        if remaining <= MAX_REPORT_FILES && total <= MAX_REPORT_BYTES {
            break;
        }
        if fs::remove_file(path).is_ok() {
            remaining -= 1;
            total = total.saturating_sub(*len);
        }
    }
}

fn write_error(path: &Path, error: &std::io::Error) -> PortError {
    PortError::Store(format!(
        "could not write the error report at {}: {error}",
        path.display()
    ))
}

fn read_error(dir: &Path, error: &std::io::Error) -> PortError {
    PortError::Store(format!(
        "could not read the error reports at {}: {error}",
        dir.display()
    ))
}

/// The kind word and timestamp a report file name carries. `launch.log` is
/// the breadcrumb; `<kind>-<epoch>[-<thread>].txt` is a timestamped report.
pub fn parse_report_name(file_name: &str) -> Option<(&'static str, Option<u64>)> {
    if file_name == LAUNCH_LOG_NAME {
        return Some((ERROR_KIND_LAUNCH, None));
    }
    let stem = file_name.strip_suffix(".txt")?;
    let mut parts = stem.split('-');
    let first = parts.next()?;
    match first {
        "android" => {
            let epoch = parts.next().and_then(parse_epoch);
            Some((ERROR_KIND_ANDROID, epoch))
        }
        "kotlin" => {
            // `kotlin-init-<epoch>`: the kind word spans two segments.
            if parts.next() == Some("init") {
                Some((ERROR_KIND_KOTLIN_INIT, parts.next().and_then(parse_epoch)))
            } else {
                Some((ERROR_KIND_REPORT, None))
            }
        }
        "rust" => {
            if parts.next() == Some("panic") {
                Some((ERROR_KIND_RUST_PANIC, parts.next().and_then(parse_epoch)))
            } else {
                Some((ERROR_KIND_REPORT, None))
            }
        }
        "start" => {
            if parts.next() == Some("error") {
                Some((ERROR_KIND_START_ERROR, parts.next().and_then(parse_epoch)))
            } else {
                Some((ERROR_KIND_REPORT, None))
            }
        }
        _ => Some((ERROR_KIND_REPORT, None)),
    }
}

fn parse_epoch(segment: &str) -> Option<u64> {
    if segment.is_empty() || !segment.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    segment.parse().ok()
}

/// The epoch of the newest breadcrumb line of a `launch.log` body, so the
/// breadcrumb sorts with the other reports by when the process started.
fn launch_log_epoch(text: &str) -> Option<u64> {
    text.lines()
        .rev()
        .filter_map(|line| line.split_whitespace().next())
        .find_map(parse_epoch)
}

/// Whether `file_name` is a report file this directory lists: `launch.log` or
/// any `*.txt` file.
fn is_report_name(file_name: &str) -> bool {
    file_name == LAUNCH_LOG_NAME || file_name.ends_with(".txt")
}

fn read_text(path: &Path) -> Result<String, PortError> {
    let bytes = fs::read(path).map_err(|error| read_error(path, &error))?;
    if bytes.len() <= MAX_REPORT_TEXT_BYTES {
        return Ok(String::from_utf8_lossy(&bytes).into_owned());
    }
    Ok(String::from_utf8_lossy(&bytes[..MAX_REPORT_TEXT_BYTES]).into_owned())
}

/// The file-system adapter behind [`ErrorReportPort`] (PLT-25, DSN-09): reads
/// and deletes the report files of one error-report directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorReports {
    dir: PathBuf,
}

impl ErrorReports {
    /// Read and delete the reports of `dir` (the error-report directory itself; the
    /// caller owns the `<data-dir>/errors` arithmetic).
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// The directory this adapter reads.
    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

impl ErrorReportPort for ErrorReports {
    fn reports(&self) -> Result<Vec<ErrorReportFile>, PortError> {
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(read_error(&self.dir, &error)),
        };
        let mut reports = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| read_error(&self.dir, &error))?;
            let file_name = entry.file_name().to_string_lossy().into_owned();
            if !is_report_name(&file_name) {
                continue;
            }
            let metadata = entry
                .metadata()
                .map_err(|error| read_error(&self.dir, &error))?;
            if !metadata.is_file() {
                continue;
            }
            let Some((kind, named_epoch)) = parse_report_name(&file_name) else {
                continue;
            };
            let text = read_text(&entry.path())?;
            let timestamp_ms = if kind == ERROR_KIND_LAUNCH {
                launch_log_epoch(&text)
            } else {
                named_epoch
            };
            reports.push(ErrorReportFile {
                file_name,
                kind,
                timestamp_ms,
                text,
            });
        }
        Ok(reports)
    }

    fn clear(&self) -> Result<(), PortError> {
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(read_error(&self.dir, &error)),
        };
        for entry in entries {
            let entry = entry.map_err(|error| read_error(&self.dir, &error))?;
            let file_name = entry.file_name().to_string_lossy().into_owned();
            if !is_report_name(&file_name) {
                continue;
            }
            let metadata = entry
                .metadata()
                .map_err(|error| read_error(&self.dir, &error))?;
            if !metadata.is_file() {
                continue;
            }
            match fs::remove_file(entry.path()) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(read_error(&self.dir, &error)),
            }
        }
        Ok(())
    }

    fn write_report(&self, stem: &str, epoch_ms: u64, text: &str) -> Result<String, PortError> {
        let path = write_timestamped_report(&self.dir, stem, epoch_ms, text)?;
        Ok(path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default())
    }
}

/// The adapter of a build with no error-report directory (a store without a data
/// dir): every read answers empty, the delete is a no-op, a write answers the
/// name it would have had without touching the file system, nothing panics.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NoErrorReports;

impl ErrorReportPort for NoErrorReports {
    fn reports(&self) -> Result<Vec<ErrorReportFile>, PortError> {
        Ok(Vec::new())
    }

    fn clear(&self) -> Result<(), PortError> {
        Ok(())
    }

    fn write_report(&self, stem: &str, epoch_ms: u64, text: &str) -> Result<String, PortError> {
        let _ = text;
        Ok(format!("{stem}-{epoch_ms}.txt"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "sb-crash-files-{tag}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("the temp dir is created");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }

        fn join(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }

        fn names(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(&self.0)
                .expect("the temp dir is readable")
                .map(|entry| {
                    entry
                        .expect("a readable entry")
                        .file_name()
                        .to_string_lossy()
                        .into_owned()
                })
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_panic_report_carries_thread_location_message_and_optional_backtrace() {
        let without =
            rust_panic_report(1_798_284_737_000, "main", "src/lib.rs:42:17", "boom", None);
        assert_eq!(
            without,
            "kind: rust-panic\ntimestamp: 1798284737000\nthread: main\n\
             location: src/lib.rs:42:17\nmessage: boom\n"
        );
        assert!(!without.contains("backtrace"));
        let with = rust_panic_report(
            1_798_284_737_001,
            "sb-session",
            "crates/sb-app/src/flow.rs:10:5",
            "index out of bounds",
            Some("   0: sb_app::flow\n   1: main"),
        );
        assert!(with.contains("thread: sb-session\n"));
        assert!(with.contains("location: crates/sb-app/src/flow.rs:10:5\n"));
        assert!(with.contains("message: index out of bounds\n"));
        assert!(with.ends_with("backtrace:\n   0: sb_app::flow\n   1: main\n"));
        // A backtrace that already ends in a newline is not doubled.
        let trailing = rust_panic_report(1, "main", "a:1:1", "m", Some("frame\n"));
        assert!(trailing.ends_with("backtrace:\nframe\n"));
    }

    #[test]
    fn the_start_error_report_is_the_shell_sentence() {
        let text = start_error_report(42, "the window could not open");
        assert_eq!(
            text,
            "kind: start-error\ntimestamp: 42\n\
             message: StatsBiker could not start: the window could not open\n"
        );
    }

    #[test]
    fn epoch_ms_converts_a_system_time_and_never_panics_before_the_epoch() {
        assert_eq!(
            epoch_ms(UNIX_EPOCH + std::time::Duration::from_millis(1_500)),
            1_500
        );
        assert_eq!(epoch_ms(UNIX_EPOCH), 0);
        // A time before the epoch saturates to 0 instead of panicking.
        let before = UNIX_EPOCH - std::time::Duration::from_secs(5);
        assert_eq!(epoch_ms(before), 0);
    }

    #[test]
    fn report_names_map_to_their_kind_and_timestamp() {
        assert_eq!(
            parse_report_name("launch.log"),
            Some((ERROR_KIND_LAUNCH, None))
        );
        assert_eq!(
            parse_report_name("android-1798284737000-main.txt"),
            Some((ERROR_KIND_ANDROID, Some(1_798_284_737_000)))
        );
        assert_eq!(
            parse_report_name("android-1798284737000-sb_session.txt"),
            Some((ERROR_KIND_ANDROID, Some(1_798_284_737_000)))
        );
        assert_eq!(
            parse_report_name("kotlin-init-1798284737001.txt"),
            Some((ERROR_KIND_KOTLIN_INIT, Some(1_798_284_737_001)))
        );
        assert_eq!(
            parse_report_name("rust-panic-1798284737002.txt"),
            Some((ERROR_KIND_RUST_PANIC, Some(1_798_284_737_002)))
        );
        assert_eq!(
            parse_report_name("start-error-1798284737003.txt"),
            Some((ERROR_KIND_START_ERROR, Some(1_798_284_737_003)))
        );
        // Unknown shapes stay readable as `report` with no timestamp.
        assert_eq!(
            parse_report_name("notes.txt"),
            Some((ERROR_KIND_REPORT, None))
        );
        assert_eq!(
            parse_report_name("kotlin-other-5.txt"),
            Some((ERROR_KIND_REPORT, None))
        );
        assert_eq!(
            parse_report_name("rust-other-5.txt"),
            Some((ERROR_KIND_REPORT, None))
        );
        assert_eq!(
            parse_report_name("start-other-5.txt"),
            Some((ERROR_KIND_REPORT, None))
        );
        assert_eq!(parse_report_name("android.txt"), {
            Some((ERROR_KIND_ANDROID, None))
        });
        assert_eq!(parse_report_name("image.png"), None);
        assert_eq!(parse_report_name("android-x-main.txt"), {
            Some((ERROR_KIND_ANDROID, None))
        });
        assert_eq!(parse_epoch(""), None);
        assert_eq!(parse_epoch("12a"), None);
    }

    #[test]
    fn writing_a_report_creates_the_directory_and_the_name_carries_the_epoch() {
        let temp = TempDir::new("write");
        let dir = temp.join("nested/errors");
        let path =
            write_timestamped_report(&dir, "rust-panic", 1_798_284_737_000, "kind: rust-panic\n")
                .expect("the report writes");
        assert_eq!(path, dir.join("rust-panic-1798284737000.txt"));
        assert_eq!(
            fs::read_to_string(&path).expect("the report is readable"),
            "kind: rust-panic\n"
        );
        // A writer whose directory is a file answers a store error, no panic.
        let blocked = TempDir::new("blocked");
        let file = blocked.join("errors");
        fs::write(&file, b"not a directory").expect("the blocker writes");
        let error = write_report(&file, "stem", "text").expect_err("the write fails");
        assert!(format!("{error:?}").contains("could not write the error report"));
    }

    #[test]
    fn the_directory_cap_keeps_ten_files_and_256_kb_oldest_deleted_first() {
        let temp = TempDir::new("cap");
        let dir = temp.path();
        for index in 0..14u64 {
            let path = dir.join(format!("rust-panic-{}.txt", 1_000 + index));
            fs::write(&path, format!("report {index}\n")).expect("the fixture writes");
            // Make the modification order deterministic: index 0 is the oldest.
            let stamp = UNIX_EPOCH + std::time::Duration::from_secs(1_000 + index * 10);
            let _ = filetime_set(&path, stamp);
        }
        prune(dir);
        let names = temp.names();
        assert_eq!(names.len(), MAX_REPORT_FILES);
        assert!(!names.contains(&"rust-panic-1000.txt".to_owned()));
        assert!(!names.contains(&"rust-panic-1003.txt".to_owned()));
        assert!(names.contains(&"rust-panic-1013.txt".to_owned()));

        // The byte cap: four 100 KB files shrink to two (<= 256 KB).
        let temp = TempDir::new("bytes");
        let dir = temp.path();
        for index in 0..4u64 {
            let path = dir.join(format!("android-{}-main.txt", index));
            fs::write(&path, vec![b'x'; 100 * 1024]).expect("the fixture writes");
            let stamp = UNIX_EPOCH + std::time::Duration::from_secs(2_000 + index * 10);
            let _ = filetime_set(&path, stamp);
        }
        prune(dir);
        let names = temp.names();
        assert_eq!(names, vec!["android-2-main.txt", "android-3-main.txt"]);
        // Pruning a missing directory and a directory with one file is a no-op.
        prune(&temp.join("missing"));
        prune(dir);
        assert_eq!(temp.names().len(), 2);
    }

    /// Set a file's modification time (std has no portable setter without
    /// `File::set_modified`, stable since 1.75).
    fn filetime_set(path: &Path, stamp: SystemTime) -> std::io::Result<()> {
        let file = fs::OpenOptions::new().write(true).open(path)?;
        file.set_modified(stamp)
    }

    /// PLT-25, DSN-09: the port's write lands `<stem>-<epoch>.txt` in the
    /// error-report directory with the reader's kind and timestamp (the
    /// failed-start report the boot path records), prunes the directory to the
    /// cap, and refuses a blocked path. The no-directory adapter answers the
    /// name without writing.
    #[test]
    fn the_port_writes_a_timestamped_report_the_reader_lists() {
        let temp = TempDir::new("port-write");
        let dir = temp.join("errors");
        fs::create_dir_all(&dir).expect("the fixture directory exists");
        for index in 0..11u64 {
            fs::write(dir.join(format!("android-{}-main.txt", 1_000 + index)), "x")
                .expect("the fixture writes");
        }
        let port = ErrorReports::new(&dir);
        let name = port
            .write_report(
                "start-error",
                1_798_544_286_370,
                "kind: start-error\nmessage: the start did not finish\n",
            )
            .expect("the report writes");
        assert_eq!(name, "start-error-1798544286370.txt");
        // Twelve files went in: the cap left ten, the new report among them.
        let reports = port.reports().expect("the reader answers");
        assert_eq!(reports.len(), MAX_REPORT_FILES);
        let written = reports
            .iter()
            .find(|report| report.file_name == "start-error-1798544286370.txt")
            .expect("the written report is listed");
        assert_eq!(written.kind, ERROR_KIND_START_ERROR);
        assert_eq!(written.timestamp_ms, Some(1_798_544_286_370));
        assert_eq!(
            written.text,
            "kind: start-error\nmessage: the start did not finish\n"
        );

        // A blocked path is a store error, never a panic.
        let blocked = TempDir::new("port-blocked");
        let file = blocked.join("errors");
        fs::write(&file, b"not a directory").expect("the blocker writes");
        let error = ErrorReports::new(&file)
            .write_report("start-error", 1, "text")
            .expect_err("the write fails");
        assert!(format!("{error:?}").contains("could not write the error report"));

        // With no directory the write is a no-op that still names the file.
        assert_eq!(
            NoErrorReports
                .write_report("start-error", 5, "text")
                .expect("the empty adapter answers"),
            "start-error-5.txt"
        );
    }

    #[test]
    fn the_reader_answers_the_report_files_and_skips_foreign_entries() {
        let temp = TempDir::new("read");
        let dir = temp.path();
        fs::write(
            dir.join("launch.log"),
            "1798284700000 launch pid=1 version=0.1.19\n1798284737000 launch pid=2 version=0.1.19\n",
        )
        .expect("the breadcrumb writes");
        fs::write(
            dir.join("rust-panic-1798284730000.txt"),
            "kind: rust-panic\n",
        )
        .expect("the panic report writes");
        fs::write(dir.join("notes.md"), "not a report").expect("the foreign file writes");
        fs::create_dir(dir.join("nested")).expect("the nested dir is created");

        let port = ErrorReports::new(dir);
        assert_eq!(port.dir(), dir);
        let mut reports = port.reports().expect("the reader answers");
        reports.sort_by(|left, right| left.file_name.cmp(&right.file_name));
        assert_eq!(reports.len(), 2);

        let launch = &reports[0];
        assert_eq!(launch.file_name, "launch.log");
        assert_eq!(launch.kind, ERROR_KIND_LAUNCH);
        assert_eq!(launch.timestamp_ms, Some(1_798_284_737_000));
        assert!(launch.text.contains("launch pid=2"));

        let panic = &reports[1];
        assert_eq!(panic.file_name, "rust-panic-1798284730000.txt");
        assert_eq!(panic.kind, ERROR_KIND_RUST_PANIC);
        assert_eq!(panic.timestamp_ms, Some(1_798_284_730_000));
        assert_eq!(panic.text, "kind: rust-panic\n");

        // A launch.log without a readable breadcrumb line has no timestamp.
        let empty_temp = TempDir::new("launch-empty");
        fs::write(empty_temp.join("launch.log"), "garbage\n").expect("the breadcrumb writes");
        let empty = ErrorReports::new(empty_temp.path());
        let only = empty.reports().expect("the reader answers");
        assert_eq!(only.len(), 1);
        assert_eq!(only[0].timestamp_ms, None);

        // A missing directory reads as empty.
        let missing = ErrorReports::new(temp.join("does-not-exist"));
        assert!(missing.reports().expect("the reader answers").is_empty());
    }

    #[test]
    fn a_reader_failure_is_a_store_error() {
        // A directory path that is a file cannot be listed.
        let temp = TempDir::new("reader-error");
        let file = temp.join("errors");
        fs::write(&file, b"not a directory").expect("the blocker writes");
        let port = ErrorReports::new(&file);
        let error = port.reports().expect_err("the read fails");
        assert!(format!("{error:?}").contains("could not read the error reports"));
        let clear_error = port.clear().expect_err("the delete fails");
        assert!(format!("{clear_error:?}").contains("could not read the error reports"));
    }

    #[test]
    fn clear_deletes_the_report_files_and_keeps_foreign_ones() {
        let temp = TempDir::new("clear");
        let dir = temp.path();
        fs::write(dir.join("launch.log"), "1 launch\n").expect("writes");
        fs::write(dir.join("kotlin-init-5.txt"), "kind: kotlin-init\n").expect("writes");
        fs::write(dir.join("keep.md"), "keep").expect("writes");
        let port = ErrorReports::new(dir);
        assert_eq!(port.reports().expect("answers").len(), 2);
        port.clear().expect("the delete answers");
        let remaining = port.reports().expect("answers");
        assert!(remaining.is_empty());
        assert_eq!(temp.names(), vec!["keep.md"]);
        // A second clear and a clear on a missing directory are no-ops.
        port.clear().expect("the second delete answers");
        ErrorReports::new(temp.join("missing"))
            .clear()
            .expect("a missing directory clears");
    }

    #[test]
    fn the_no_crash_adapter_answers_empty_and_clears() {
        let port = NoErrorReports;
        assert!(port.reports().expect("answers").is_empty());
        port.clear().expect("clears");
    }

    /// A report file larger than the read cap is cut to the cap, never read
    /// whole into the UI answer.
    #[test]
    fn a_report_beyond_the_read_cap_is_truncated() {
        let temp = TempDir::new("read-cap");
        fs::write(
            temp.join("android-1000-main.txt"),
            vec![b'x'; MAX_REPORT_TEXT_BYTES + 1024],
        )
        .expect("the big report writes");
        let port = ErrorReports::new(temp.path());
        let reports = port.reports().expect("the reader answers");
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].text.len(), MAX_REPORT_TEXT_BYTES);
        assert_eq!(reports[0].kind, ERROR_KIND_ANDROID);
    }

    /// PLT-25: a launch leaves one breadcrumb line per process start. The
    /// phone's Kotlin `SbApplication.onCreate` writes its line at the earliest
    /// user code; the shared shell asks here after resolving the same
    /// directory and adds its own line only when the process's line never
    /// landed (the laptop, which has no Kotlin layer, gets its only line this
    /// way). One process never leaves two lines.
    #[test]
    fn plt25_a_launch_leaves_one_breadcrumb_line_per_process_start() {
        let temp = TempDir::new("launch-breadcrumb");
        let dir = temp.path();

        // A fresh process on the laptop: no Kotlin layer, so the shell writes
        // the one line, in the Kotlin writer's exact format.
        assert!(
            ensure_launch_breadcrumb(dir, 1_798_284_700_000, 4242, "0.1.26")
                .expect("the breadcrumb writes")
        );
        assert_eq!(
            fs::read_to_string(dir.join(LAUNCH_LOG_NAME)).expect("the breadcrumb is readable"),
            "1798284700000 launch pid=4242 version=0.1.26\n"
        );

        // The same process asking again writes nothing: one line per process.
        assert!(
            !ensure_launch_breadcrumb(dir, 1_798_284_700_500, 4242, "0.1.26")
                .expect("the second ask answers")
        );
        assert_eq!(
            fs::read_to_string(dir.join(LAUNCH_LOG_NAME)).expect("the breadcrumb is readable"),
            "1798284700000 launch pid=4242 version=0.1.26\n"
        );

        // A new process starts after `am force-stop`: its pid is not in the
        // file, so its line is appended — the file holds every start.
        assert!(
            ensure_launch_breadcrumb(dir, 1_798_284_737_000, 5001, "0.1.26")
                .expect("the next start writes")
        );
        assert_eq!(
            fs::read_to_string(dir.join(LAUNCH_LOG_NAME)).expect("the breadcrumb is readable"),
            "1798284700000 launch pid=4242 version=0.1.26\n\
             1798284737000 launch pid=5001 version=0.1.26\n"
        );
        let launch = ErrorReports::new(dir)
            .reports()
            .expect("the reader answers")
            .into_iter()
            .find(|report| report.file_name == LAUNCH_LOG_NAME)
            .expect("launch.log is listed");
        assert_eq!(launch.timestamp_ms, Some(1_798_284_737_000));

        // The phone: Kotlin already wrote this process's line at the earliest
        // user code — the shell adds nothing (no duplicate line).
        let kotlin = TempDir::new("launch-kotlin");
        fs::write(
            kotlin.join(LAUNCH_LOG_NAME),
            "1798284737000 launch pid=6002 version=0.1.26\n",
        )
        .expect("the Kotlin line writes");
        assert!(
            !ensure_launch_breadcrumb(kotlin.path(), 1_798_284_739_000, 6002, "0.1.26")
                .expect("the shell ask answers")
        );
        assert_eq!(
            fs::read_to_string(kotlin.join(LAUNCH_LOG_NAME)).expect("the breadcrumb is readable"),
            "1798284737000 launch pid=6002 version=0.1.26\n"
        );

        // A Kotlin line without a trailing newline still gets a line of its
        // own, not a glued one, and a foreign line names no pid.
        let glued = TempDir::new("launch-glued");
        fs::write(
            glued.join(LAUNCH_LOG_NAME),
            "1798284737000 launch pid=6003 version=0.1.26",
        )
        .expect("the breadcrumb writes");
        assert!(launch_breadcrumb_missing("garbage\n", 6004));
        assert!(
            ensure_launch_breadcrumb(glued.path(), 1_798_284_740_000, 6004, "0.1.26")
                .expect("the line appends")
        );
        assert_eq!(
            fs::read_to_string(glued.join(LAUNCH_LOG_NAME)).expect("the breadcrumb is readable"),
            "1798284737000 launch pid=6003 version=0.1.26\n\
             1798284740000 launch pid=6004 version=0.1.26\n"
        );
    }

    /// PLT-25: the shell's own launch line is best effort — a blocked
    /// directory (a file where `errors/` should be) answers a store error, so
    /// the caller can ignore it without the start failing.
    #[test]
    fn plt25_a_blocked_launch_breadcrumb_answers_an_error() {
        let temp = TempDir::new("launch-blocked");
        let blocked = temp.join("errors");
        fs::write(&blocked, b"not a directory").expect("the blocker writes");
        let error = ensure_launch_breadcrumb(&blocked, 1_798_284_700_000, 1, "0.1.26")
            .expect_err("the blocked directory fails the write");
        assert!(format!("{error:?}").contains("could not write the error report"));

        // A directory that holds a directory named launch.log cannot be read
        // as text either.
        let nested = TempDir::new("launch-dir");
        fs::create_dir(nested.join(LAUNCH_LOG_NAME)).expect("the nested dir is created");
        let error = ensure_launch_breadcrumb(nested.path(), 1_798_284_700_000, 1, "0.1.26")
            .expect_err("the unreadable breadcrumb fails");
        assert!(format!("{error:?}").contains("could not read the error reports"));
    }
}
