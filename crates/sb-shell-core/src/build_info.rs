//! The host, build, process and startup facts the failed-start report and the
//! diagnostics export carry (issue 756).
//!
//! The facts are read at the shell edge (this crate) and handed to `sb-app` as
//! plain structs: `sb-app` reads no environment, no clock and no file system.
//! Every value is a fixed word, the OS/arch/device-model strings, the build
//! commit, a pid and two monotonic numbers — **no path, no secret, no
//! credential and no ride data** (PLT-25, DSN-09).
//!
//! * **Build commit.** `option_env!("GITHUB_SHA")` is set in every GitHub
//!   Actions job (CI and release); a build cut outside Actions honestly says
//!   `unknown`.
//! * **OS release / device model.** On Android the Kotlin `Probe` answers
//!   `<Build.VERSION.RELEASE> (API <SDK_INT>)` and `Build.MODEL` over the JNI
//!   bridge; on the laptop the OS release is the `PRETTY_NAME` line of
//!   `/etc/os-release` (only that value leaves the function) and there is no
//!   device-model API, so the field is the empty string.
//! * **Process uptime** is milliseconds since the shared shell's entry
//!   ([`mark_process_start`], called first in `run()` and, as the fallback for
//!   test binaries, in `Startup::open_bounded`) — not kernel uptime.

use std::sync::OnceLock;
use std::time::Instant;

/// The instant this process entered the shared shell (issue 756).
static PROCESS_START: OnceLock<Instant> = OnceLock::new();

/// Mark the process start instant once; later calls are no-ops (issue 756).
pub fn mark_process_start() {
    let _ = PROCESS_START.get_or_init(Instant::now);
}

/// The build commit the binary was cut from (`GITHUB_SHA` in Actions), or
/// `unknown` for a build outside Actions (issue 756).
pub fn build_commit() -> &'static str {
    option_env!("GITHUB_SHA").unwrap_or("unknown")
}

/// Which shell this binary is: `phone` on Android, `laptop` elsewhere
/// (issue 756).
pub fn shell_kind() -> &'static str {
    if cfg!(target_os = "android") {
        "phone"
    } else {
        "laptop"
    }
}

/// The target OS word (`android`, `linux`, `macos`, `windows`, …) (issue 756).
pub fn os() -> &'static str {
    std::env::consts::OS
}

/// The target architecture word (`aarch64`, `x86_64`, …) (issue 756).
pub fn arch() -> &'static str {
    std::env::consts::ARCH
}

/// The OS release string: on Android `<RELEASE> (API <n>)`, on the laptop the
/// `PRETTY_NAME` of `/etc/os-release`, otherwise `unknown` (issue 756).
#[cfg(target_os = "android")]
pub fn os_release() -> String {
    sb_adapter_android::os_release()
}

/// The OS release string: on Android `<RELEASE> (API <n>)`, on the laptop the
/// `PRETTY_NAME` of `/etc/os-release`, otherwise `unknown` (issue 756).
#[cfg(not(target_os = "android"))]
pub fn os_release() -> String {
    if let Ok(text) = std::fs::read_to_string("/etc/os-release") {
        for line in text.lines() {
            if let Some(value) = line.strip_prefix("PRETTY_NAME=") {
                let value = value.trim().trim_matches('"').trim();
                if !value.is_empty() {
                    return value.to_owned();
                }
            }
        }
    }
    "unknown".to_owned()
}

/// The device model: `Build.MODEL` on Android, the empty string where the
/// platform has no such API (issue 756).
#[cfg(target_os = "android")]
pub fn device_model() -> String {
    sb_adapter_android::device_model()
}

/// The device model: `Build.MODEL` on Android, the empty string where the
/// platform has no such API (issue 756).
#[cfg(not(target_os = "android"))]
pub fn device_model() -> String {
    String::new()
}

/// The process id (issue 756).
pub fn process_id() -> u32 {
    std::process::id()
}

/// Milliseconds since this process entered the shared shell (issue 756). Not
/// kernel uptime; the first call marks the start when nothing marked it yet.
pub fn process_uptime_ms() -> u64 {
    let start = PROCESS_START.get_or_init(Instant::now);
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// The host and build facts of this process (issue 756).
pub fn host_facts() -> sb_app::HostFacts {
    sb_app::HostFacts {
        shell: shell_kind().to_owned(),
        os: os().to_owned(),
        os_release: os_release(),
        arch: arch().to_owned(),
        device_model: device_model(),
        build_commit: build_commit().to_owned(),
    }
}

/// The process facts of this process (issue 756).
pub fn process_facts() -> sb_app::ProcessFacts {
    sb_app::ProcessFacts {
        pid: process_id(),
        uptime_ms: process_uptime_ms(),
    }
}

/// The latest shell start's progress as the report and export carry it
/// (issue 755, issue 756), or `None` before any start ran in this process.
pub fn startup_facts() -> Option<sb_app::StartupFacts> {
    crate::startup::current_progress().map(|progress| sb_app::StartupFacts {
        state: progress.state,
        stage: progress.stage,
        elapsed_ms: progress.stage_ms,
        stages: progress
            .trail
            .into_iter()
            .map(|stage| sb_app::StartupStage {
                name: stage.name,
                at_ms: stage.at_ms,
            })
            .collect(),
    })
}

/// The host, build, process and startup context of the diagnostics export
/// (issue 756): empty startup fields before any start ran.
pub fn diagnostics_context() -> sb_app::DiagnosticsContext {
    sb_app::DiagnosticsContext {
        host: host_facts(),
        process: process_facts(),
        startup: startup_facts().unwrap_or_default(),
        failures: sb_ports::failure_snapshot(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_facts_are_the_process_own_words() {
        assert!(matches!(shell_kind(), "phone" | "laptop"));
        assert_eq!(os(), std::env::consts::OS);
        assert_eq!(arch(), std::env::consts::ARCH);
        assert_eq!(process_id(), std::process::id());
        assert!(!build_commit().is_empty());
        assert!(!os_release().is_empty());
    }

    #[test]
    fn the_process_uptime_never_goes_backwards() {
        mark_process_start();
        let first = process_uptime_ms();
        let second = process_uptime_ms();
        assert!(second >= first);
        let host = host_facts();
        assert_eq!(host.os, std::env::consts::OS);
        assert_eq!(host.shell, shell_kind());
        let process = process_facts();
        assert_eq!(process.pid, std::process::id());
    }
}
