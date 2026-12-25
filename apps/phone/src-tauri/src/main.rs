//! Desktop-shaped entry point (feature `shell`) for a local `cargo tauri dev`
//! preview of the phone shell.
//!
//! Android does not start the app through this binary: the generated project
//! (`gen/android`, BE-91/BE-92) loads the library (`sb_shell_phone_lib`) and
//! calls the `mobile_entry_point` on [`sb_shell_phone_lib::run`]. So there is
//! no `--version` flag here — the phone reports its version through
//! `tauri.properties` derived from `Cargo.toml` (D-APK-5), not through a CLI.
//!
//! The window, the command surface and the composition root are
//! `sb-shell-core`; `main.rs` adds only the entry.

#[cfg(feature = "shell")]
fn main() {
    sb_shell_phone_lib::run();
}

#[cfg(not(feature = "shell"))]
fn main() {
    eprintln!("built without --features shell: there is no window in this build");
}
