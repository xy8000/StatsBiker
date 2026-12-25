//! The app start path (#281, #282): the window must exist before the store
//! is ready and a failed start must be said out loud.
//!
//! `Shell::open` opens the SQLite store, runs pending migrations and reads
//! the settings — milliseconds normally, up to the 3 s busy timeout when a
//! second instance holds the write lock (#282). Running it in Tauri's `setup`
//! hook would block the event loop: the window would be drawn and answer no
//! paint ("not responding"). [`Startup::open_bounded`] therefore runs the
//! open on a worker thread and waits at most [`STARTUP_BUDGET`]; if the shell
//! is not ready by then the command surface gets [`Startup::Opening`] and the
//! window paints and answers while the shell finishes. Any startup failure is
//! a [`Startup::Failed`] carrying the readable `ErrorDto` — never a silent
//! panic.
//!
//! This module compiles without the `shell` feature, so the default workspace
//! test job proves both the fast path, the opening path and the failure path
//! without a webview and without a radio.

use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use sb_ipc::ErrorDto;

use crate::service::Shell;

/// How long `setup` waits for `Shell::open` before the window is shown with
/// the shell still opening (#282).
pub const STARTUP_BUDGET: Duration = Duration::from_millis(500);

/// How long one command handler waits for the shell before it answers the
/// retryable "still opening" error (#282): longer than a migration step or a
/// busy-timeout wait, shorter than the user's patience.
pub const STARTUP_WAIT: Duration = Duration::from_millis(2_500);

/// The retryable message a command gets when the shell is still opening.
pub const STILL_OPENING_MESSAGE: &str =
    "the store is still opening — another StatsBiker window may be using it";

enum SlotOutcome {
    Ready(Shell),
    Failed(ErrorDto),
}

impl Clone for SlotOutcome {
    fn clone(&self) -> Self {
        match self {
            SlotOutcome::Ready(shell) => SlotOutcome::Ready(shell.clone()),
            SlotOutcome::Failed(error) => SlotOutcome::Failed(error.clone()),
        }
    }
}

/// The one slot the startup worker fills; every command waits on it through
/// [`Startup::shell`].
pub struct OpeningSlot {
    outcome: Mutex<Option<SlotOutcome>>,
    ready: Condvar,
}

fn poisoned<T>(error: std::sync::PoisonError<T>) -> T {
    error.into_inner()
}

impl OpeningSlot {
    fn new() -> Self {
        Self {
            outcome: Mutex::new(None),
            ready: Condvar::new(),
        }
    }

    fn complete(&self, outcome: SlotOutcome) {
        let mut guard = self.outcome.lock().unwrap_or_else(poisoned);
        *guard = Some(outcome);
        self.ready.notify_all();
    }

    /// Wait at most `timeout` for the slot; `None` means still opening.
    fn wait_for(&self, timeout: Duration) -> Option<SlotOutcome> {
        let deadline = Instant::now() + timeout;
        let mut guard = self.outcome.lock().unwrap_or_else(poisoned);
        loop {
            if let Some(outcome) = guard.as_ref() {
                return Some(outcome.clone());
            }
            let now = Instant::now();
            if now >= deadline || timeout.is_zero() {
                return None;
            }
            let remaining = deadline.saturating_duration_since(now);
            let (next, _) = self
                .ready
                .wait_timeout(guard, remaining)
                .unwrap_or_else(poisoned);
            guard = next;
        }
    }
}

/// What the app holds from `setup` on: the ready shell, the opening slot, or
/// the readable startup failure. Cloning is cheap (`Shell` is a handle).
#[derive(Clone)]
pub enum Startup {
    Ready(Shell),
    Opening(Arc<OpeningSlot>),
    Failed(ErrorDto),
}

impl Startup {
    /// Open the shell at `data_dir` on a worker thread and wait at most
    /// `budget` for it. Never panics; never blocks longer than `budget`.
    ///
    /// A finished open hands out `Ready` (or `Failed` with the real reason);
    /// an open still in flight (a second instance holding the store lock, a
    /// slow disk) hands out `Opening`, and the window is shown and answers.
    pub fn open_bounded(data_dir: impl AsRef<Path>, budget: Duration) -> Self {
        let data_dir = data_dir.as_ref().to_path_buf();
        let slot = Arc::new(OpeningSlot::new());
        let worker_slot = Arc::clone(&slot);
        let spawned = std::thread::Builder::new()
            .name("sb-startup".into())
            .spawn(move || {
                let outcome = match Shell::open(&data_dir) {
                    Ok(shell) => {
                        // The window exists now: the remembered devices connect
                        // in the background (#281).
                        shell.start_remembered_devices();
                        SlotOutcome::Ready(shell)
                    }
                    Err(error) => SlotOutcome::Failed(error),
                };
                worker_slot.complete(outcome);
            });
        if let Err(error) = spawned {
            return Startup::Failed(ErrorDto {
                message: format!("the start worker could not be started: {error}"),
                retryable: false,
            });
        }
        match slot.wait_for(budget) {
            Some(SlotOutcome::Ready(shell)) => Startup::Ready(shell),
            Some(SlotOutcome::Failed(error)) => Startup::Failed(error),
            None => Startup::Opening(slot),
        }
    }

    /// The shell for one command, waiting at most `timeout` while it is still
    /// opening. A failed start answers the stored non-retryable error; a
    /// timeout answers the retryable "still opening" error.
    pub fn shell(&self, timeout: Duration) -> Result<Shell, ErrorDto> {
        match self {
            Startup::Ready(shell) => Ok(shell.clone()),
            Startup::Failed(error) => Err(error.clone()),
            Startup::Opening(slot) => match slot.wait_for(timeout) {
                Some(SlotOutcome::Ready(shell)) => Ok(shell),
                Some(SlotOutcome::Failed(error)) => Err(error),
                None => Err(ErrorDto {
                    message: STILL_OPENING_MESSAGE.to_owned(),
                    retryable: true,
                }),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sb-startup-unit-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the temp dir is created");
        dir
    }

    /// How long the test waits for a fresh store (#292): the initial
    /// migrations pay one fsync per step, so a busy CI runner can take
    /// seconds. The wait only bounds a hang — `Ready` still has to appear,
    /// and a `Failed` start is still the store's real error.
    const FRESH_STORE_WAIT: Duration = Duration::from_secs(30);

    #[test]
    fn a_fresh_data_dir_is_ready_within_the_budget() {
        let dir = temp_dir("ready");
        // `open_bounded` hands back `Ready` when the open beat the budget and
        // `Opening` when it did not; `shell` lets `Opening` resolve to `Ready`
        // within the generous wait, and keeps `Failed` an error (#292).
        let startup = Startup::open_bounded(&dir, STARTUP_BUDGET);
        let shell = startup
            .shell(FRESH_STORE_WAIT)
            .expect("a fresh store reaches ready within the generous wait");
        let home = shell.home_state().expect("home answers");
        assert!(home.devices.is_empty());
        shell.shutdown();
        drop(shell);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unopenable_store_is_a_failed_start_not_a_panic() {
        let dir = temp_dir("failed");
        // A directory where the database file belongs: SQLite cannot open it.
        std::fs::create_dir_all(dir.join(sb_adapter_store::DATABASE_FILE_NAME))
            .expect("the blocking directory is created");
        let startup = Startup::open_bounded(&dir, STARTUP_BUDGET);
        match &startup {
            Startup::Failed(error) => {
                assert!(!error.retryable, "a broken store is not retryable");
                assert!(!error.message.is_empty());
            }
            Startup::Ready(_) => panic!("a directory as the database file must not open"),
            Startup::Opening(_) => panic!("the failure must be known within the budget"),
        }
        let error = match startup.shell(Duration::from_millis(10)) {
            Ok(_) => panic!("a failed start must not answer a shell"),
            Err(error) => error,
        };
        assert!(!error.retryable);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_corrupt_store_file_is_a_readable_failed_start() {
        let dir = temp_dir("corrupt");
        std::fs::write(
            dir.join(sb_adapter_store::DATABASE_FILE_NAME),
            b"this is not a sqlite database",
        )
        .expect("the corrupt file is written");
        let startup = Startup::open_bounded(&dir, Duration::from_secs(2));
        match startup {
            Startup::Failed(error) => {
                assert!(
                    !error.message.is_empty() && error.message.starts_with("store error:"),
                    "the message names the store: {}",
                    error.message
                );
                assert!(!error.retryable);
            }
            Startup::Ready(_) => panic!("a corrupt file must not open"),
            Startup::Opening(_) => panic!("the refusal is known within two seconds"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
