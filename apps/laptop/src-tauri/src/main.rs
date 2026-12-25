//! Desktop entry point (feature `shell`).
//!
//! The binary adds only the entry: the window, the command surface and the
//! composition root are `sb-shell-core` (`sb_shell_laptop::run`), the same
//! crates `cargo test` exercises without a window.
//!
//! `--version` / `-V` prints `StatsBiker <version>` and exits before any
//! window is created. The version is `env!("CARGO_PKG_VERSION")` — the one
//! version source, `[workspace.package] version` in the root Cargo.toml, which
//! the release tag v<version> and the UI footer (ui/src/version.generated.ts)
//! also name. The release workflow runs this flag on the packaged binary to
//! prove the shipped artifact reports the version its tag names.

/// Print the version and exit when asked (`--version` or `-V`).
fn print_version_if_asked() -> bool {
    let asked = std::env::args()
        .skip(1)
        .any(|arg| arg == "--version" || arg == "-V");
    if asked {
        println!("StatsBiker {}", env!("CARGO_PKG_VERSION"));
    }
    asked
}

#[cfg(feature = "shell")]
fn main() {
    if print_version_if_asked() {
        return;
    }
    sb_shell_laptop::run();
}

#[cfg(not(feature = "shell"))]
fn main() {
    if print_version_if_asked() {
        return;
    }
    eprintln!("built without --features shell: there is no window in this build");
}
