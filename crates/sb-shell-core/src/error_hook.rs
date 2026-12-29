//! The Rust-side crash capturer (PLT-25, DSN-09 diagnostics error-report surface).
//!
//! Two deaths leave their own file in `<data-dir>/errors/`:
//!
//! * a Rust panic — the hook [`install_panic_hook`] installs at the top of
//!   [`crate::run`] (before the builder) writes `rust-panic-<epoch>.txt` with
//!   the thread, the panic location, the message and — when `RUST_BACKTRACE`
//!   is set — a captured backtrace, then chains to the previous hook so the
//!   default stderr print stays;
//! * a `sb_shell_core::run` `Err` — the app roots call
//!   [`record_start_error`] before `exit(1)` and get
//!   `start-error-<epoch>.txt` naming the error.
//!
//! The error-report directory is resolved once in `setup` (`app.path().app_data_dir()`
//! → `<data-dir>/errors`, the same directory the Kotlin `SbApplication`
//! writes to on the phone) and held in a [`OnceLock`]. An unset path is a
//! silent no-op: the hook is installed only by [`crate::run`], never in a test
//! binary, and a panic in a test writes no crash file. The hook never panics
//! itself: every step is wrapped and failures are ignored.
//!
//! The file work lives in `sb-adapter-export::crash`; this module only
//! resolves the directory and formats the panic/start-error text.

use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::SystemTime;

use sb_adapter_export::error_reports as errors;

/// The error-report directory the hook and the start-error path write to; `None`
/// until `setup` resolved the app data directory.
static ERROR_DIR: OnceLock<PathBuf> = OnceLock::new();

/// The non-string panic payload message.
const NON_STRING_PANIC: &str = "<non-string panic payload>";

/// Record the error-report directory (called once in `run`'s `setup` with
/// `<app_data_dir>/errors`). A second call keeps the first path.
pub fn set_error_dir(dir: PathBuf) {
    let _ = ERROR_DIR.set(dir);
}

/// Append this process's launch breadcrumb line (PLT-25, issue 563) to
/// `launch.log` in the resolved error-report directory when the file does not
/// already carry it. The phone's Kotlin `SbApplication.onCreate` writes the
/// earliest line of a process; this is the shared shell's own line for a
/// process whose Kotlin line never landed — and the laptop's only launch line
/// (both platforms share the shell). One process leaves one line: a pid that
/// is already in the file adds nothing. Returns whether a line was written;
/// an unresolved directory (a test binary, or a failure before `setup` ran)
/// or a blocked directory is a silent no-op that never fails the start.
pub fn record_launch_breadcrumb() -> bool {
    let Some(dir) = error_dir() else {
        return false;
    };
    let epoch = errors::epoch_ms(SystemTime::now());
    errors::ensure_launch_breadcrumb(dir, epoch, std::process::id(), env!("CARGO_PKG_VERSION"))
        .unwrap_or(false)
}

/// The error-report directory, or `None` while `setup` has not resolved it (then
/// every capture is a silent no-op — a test binary never sets it).
pub fn error_dir() -> Option<&'static Path> {
    ERROR_DIR.get().map(PathBuf::as_path)
}

/// Install the Rust panic hook: write `rust-panic-<epoch>.txt` into the crash
/// directory, then chain to the previous hook. Called at the top of
/// [`crate::run`] — never from a test binary.
pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // The hook must never panic: a panic inside the hook would abort.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if let Some(dir) = error_dir() {
                let epoch = errors::epoch_ms(SystemTime::now());
                let thread = std::thread::current()
                    .name()
                    .unwrap_or("<unnamed>")
                    .to_owned();
                let location = info
                    .location()
                    .map(|location| {
                        format!(
                            "{}:{}:{}",
                            location.file(),
                            location.line(),
                            location.column()
                        )
                    })
                    .unwrap_or_else(|| "<unknown>".to_owned());
                let message = panic_message(info.payload());
                let backtrace = backtrace_enabled()
                    .then(|| std::backtrace::Backtrace::force_capture().to_string());
                write_panic_report(
                    dir,
                    epoch,
                    &thread,
                    &location,
                    &message,
                    backtrace.as_deref(),
                );
            }
        }));
        previous(info);
    }));
}

/// The text of a panic payload: `&str` and `String` verbatim, anything else
/// named.
pub fn panic_message(payload: &(dyn Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_owned()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        NON_STRING_PANIC.to_owned()
    }
}

/// Whether the panic report should capture a backtrace: `RUST_BACKTRACE` is
/// set to something other than `0`.
fn backtrace_enabled() -> bool {
    std::env::var_os("RUST_BACKTRACE").is_some_and(|value| value != "0")
}

/// Write `rust-panic-<epoch>.txt` into `dir`; returns the written path.
pub fn write_panic_report(
    dir: &Path,
    epoch: u64,
    thread: &str,
    location: &str,
    message: &str,
    backtrace: Option<&str>,
) -> Option<PathBuf> {
    let text = errors::rust_panic_report(epoch, thread, location, message, backtrace);
    errors::write_timestamped_report(dir, "rust-panic", epoch, &text).ok()
}

/// Write `start-error-<epoch>.txt` for a `run()` `Err`. Returns whether a
/// report was written: with no error-report directory resolved (a test binary, or a
/// failure before `setup` ran) it is a silent no-op.
pub fn record_start_error(error: &str) -> bool {
    let Some(dir) = error_dir() else {
        return false;
    };
    let epoch = errors::epoch_ms(SystemTime::now());
    let text = errors::start_error_report(epoch, error);
    errors::write_timestamped_report(dir, "start-error", epoch, &text).is_ok()
}

/// Record one failed connect, scan or pair with the adapter's own OS text
/// (PLT-25, F3): the athlete reads the named reason sentence while the raw
/// text stays explainable without a terminal on the Diagnostics → Error
/// reports screen (`device-failure-<epoch>.txt`, kind `report`). Returns
/// whether a report was written: with no error-report directory resolved (a
/// test binary, a failure before `setup` ran) it is a silent no-op.
pub fn record_device_failure(device: &str, reason: &str, detail: &str) -> bool {
    let Some(dir) = error_dir() else {
        return false;
    };
    let epoch = errors::epoch_ms(SystemTime::now());
    let text = errors::device_failure_report(epoch, device, reason, detail);
    errors::write_timestamped_report(dir, "device-failure", epoch, &text).is_ok()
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
                "sb-crash-hook-{tag}-{}-{}",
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

    #[test]
    fn the_panic_report_carries_the_hook_fields_and_lands_in_the_directory() {
        let temp = TempDir::new("panic");
        let path = write_panic_report(
            temp.path(),
            1_798_284_737_000,
            "main",
            "crates/sb-shell-core/src/lib.rs:42:17",
            "boom",
            None,
        )
        .expect("the panic report writes");
        assert_eq!(path, temp.path().join("rust-panic-1798284737000.txt"));
        let text = std::fs::read_to_string(&path).expect("the report is readable");
        assert!(text.contains("kind: rust-panic\n"));
        assert!(text.contains("timestamp: 1798284737000\n"));
        assert!(text.contains("thread: main\n"));
        assert!(text.contains("location: crates/sb-shell-core/src/lib.rs:42:17\n"));
        assert!(text.contains("message: boom\n"));
        assert!(!text.contains("backtrace:"));

        // With a backtrace the text carries it.
        let with = write_panic_report(
            temp.path(),
            1_798_284_737_001,
            "sb-session",
            "src/flow.rs:10:5",
            "index out of bounds",
            Some("   0: sb_app::flow"),
        )
        .expect("the second report writes");
        let text = std::fs::read_to_string(&with).expect("the report is readable");
        assert!(text.ends_with("backtrace:\n   0: sb_app::flow\n"));
    }

    #[test]
    fn the_panic_message_reads_str_string_payloads_and_names_anything_else() {
        let borrowed: &'static str = "borrowed boom";
        assert_eq!(panic_message(&borrowed), "borrowed boom");
        let owned = String::from("owned boom");
        assert_eq!(panic_message(&owned), "owned boom");
        assert_eq!(panic_message(&7u32), NON_STRING_PANIC);
    }

    #[test]
    fn backtrace_is_enabled_only_by_a_set_non_zero_rust_backtrace() {
        // The test harness runs with RUST_BACKTRACE unset or set by the
        // runner; assert the rule directly on the environment the test sees.
        let expected = std::env::var_os("RUST_BACKTRACE").is_some_and(|value| value != "0");
        assert_eq!(backtrace_enabled(), expected);
    }

    /// A test binary never resolves a error-report directory: the hook writes nothing
    /// and the start-error capture is a silent no-op. A panic in a `#[test]`
    /// (caught here with `catch_unwind`) must not create a crash file.
    #[test]
    fn a_panic_in_a_test_binary_writes_no_crash_files() {
        assert!(
            error_dir().is_none(),
            "no test sets the error-report directory"
        );
        assert!(!record_start_error("the window could not open"));
        assert!(!record_launch_breadcrumb());
        let panic = std::panic::catch_unwind(|| {
            panic!("expected test panic — must not be captured");
        });
        assert!(panic.is_err());
        assert!(error_dir().is_none());
    }

    /// Installing the hook chains to the previous hook (the default stderr
    /// print stays) and captures nothing while no directory is resolved.
    #[test]
    fn the_installed_hook_chains_and_is_a_no_op_without_a_directory() {
        assert!(error_dir().is_none());
        let original = std::panic::take_hook();
        install_panic_hook();
        let outcome = std::thread::Builder::new()
            .name("sb-test-panic".into())
            .spawn(|| {
                let caught = std::panic::catch_unwind(|| panic!("hook test panic"));
                caught.is_err()
            })
            .expect("the thread spawns")
            .join();
        std::panic::set_hook(original);
        assert!(matches!(outcome, Ok(true) | Err(_)));
        assert!(error_dir().is_none());
    }
}
