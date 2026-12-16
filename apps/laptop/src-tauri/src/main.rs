//! Desktop entry point (feature `shell`).
//!
//! The window is the only thing this binary adds: the composition root, the
//! store and the radio are the same crates `cargo test` exercises without it.

#[cfg(feature = "shell")]
fn main() {
    use tauri::Manager;

    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .expect("the platform has an application data directory");
            let state =
                sb_shell_laptop::commands::state(data_dir).expect("the store opens at start");
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            sb_shell_laptop::commands::capabilities,
            sb_shell_laptop::commands::pair_trainer,
        ])
        .run(tauri::generate_context!())
        .expect("run StatsBiker");
}

#[cfg(not(feature = "shell"))]
fn main() {
    eprintln!("built without --features shell: there is no window in this build");
}
