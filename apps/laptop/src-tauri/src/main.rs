//! Desktop entry point (feature `shell`).
//!
//! The window is the only thing this binary adds: the composition root, the
//! store and the radio are the same crates `cargo test` exercises without it.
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

    use sb_ipc::ErrorDto;
    use tauri::Manager;

    let outcome = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // #281/#282: never open the store on the main thread and never
            // abort with `.expect`. The window is created and paints first;
            // a slow or failed start is a readable state the UI shows.
            let startup = match app.path().app_data_dir() {
                Ok(dir) => sb_shell_laptop::startup::Startup::open_bounded(
                    dir,
                    sb_shell_laptop::startup::STARTUP_BUDGET,
                ),
                Err(error) => sb_shell_laptop::startup::Startup::Failed(ErrorDto {
                    message: format!("the platform has no application data directory: {error}"),
                    retryable: false,
                }),
            };
            app.manage(sb_shell_laptop::commands::AppState(startup));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            sb_shell_laptop::commands::capabilities,
            sb_shell_laptop::commands::scan_devices,
            sb_shell_laptop::commands::stop_scan,
            sb_shell_laptop::commands::pair_device,
            sb_shell_laptop::commands::forget_device,
            sb_shell_laptop::commands::devices_state,
            sb_shell_laptop::commands::device_readings,
            sb_shell_laptop::commands::home_state,
            sb_shell_laptop::commands::workout_library,
            sb_shell_laptop::commands::restore_starter_workouts,
            sb_shell_laptop::commands::choose_workout,
            sb_shell_laptop::commands::set_repeats,
            sb_shell_laptop::commands::pre_ride_check,
            sb_shell_laptop::commands::go,
            sb_shell_laptop::commands::session_state,
            sb_shell_laptop::commands::pause,
            sb_shell_laptop::commands::resume,
            sb_shell_laptop::commands::next_block,
            sb_shell_laptop::commands::step_scale,
            sb_shell_laptop::commands::set_control_mode,
            sb_shell_laptop::commands::reopen_notice,
            sb_shell_laptop::commands::notice_action,
            sb_shell_laptop::commands::start_free_ride,
            sb_shell_laptop::commands::set_gear,
            sb_shell_laptop::commands::set_free_target,
            sb_shell_laptop::commands::finish_ride,
            sb_shell_laptop::commands::ride_summary,
            sb_shell_laptop::commands::ride_history,
            sb_shell_laptop::commands::ride_detail,
            sb_shell_laptop::commands::export_preview,
            sb_shell_laptop::commands::export_ride,
            sb_shell_laptop::commands::backup_preview,
            sb_shell_laptop::commands::restore_preview,
            sb_shell_laptop::commands::backup_store,
            sb_shell_laptop::commands::restore_backup,
            sb_shell_laptop::commands::schema_status,
            sb_shell_laptop::commands::rollback_schema,
            sb_shell_laptop::commands::connection_log_preview,
            sb_shell_laptop::commands::export_connection_log,
            sb_shell_laptop::commands::pick_export_destination,
            sb_shell_laptop::commands::pick_backup_file,
            sb_shell_laptop::commands::save_settings,
            sb_shell_laptop::commands::athlete_settings,
            sb_shell_laptop::commands::save_max_hr,
            sb_shell_laptop::commands::estimate_max_hr,
            sb_shell_laptop::commands::save_athlete_name,
            sb_shell_laptop::commands::retention_state,
            sb_shell_laptop::commands::retention_preview,
            sb_shell_laptop::commands::save_retention_policy,
            sb_shell_laptop::commands::delete_ride,
            sb_shell_laptop::commands::delete_expired_rides,
            sb_shell_laptop::commands::duplicate_candidates,
            sb_shell_laptop::commands::merge_rides,
            sb_shell_laptop::commands::set_ftp,
            sb_shell_laptop::commands::set_source_priority,
            sb_shell_laptop::commands::set_device_role,
            sb_shell_laptop::commands::resume_unfinished_ride,
            sb_shell_laptop::commands::start_fresh,
            sb_shell_laptop::commands::sync_status,
            sb_shell_laptop::commands::set_sync_switch,
            sb_shell_laptop::commands::set_credential,
            sb_shell_laptop::commands::probe_credential,
            sb_shell_laptop::commands::disconnect,
            sb_shell_laptop::commands::sync_now,
            sb_shell_laptop::commands::repair_ride,
            sb_shell_laptop::commands::sync_audit,
            sb_shell_laptop::commands::sync_audit_preview,
            sb_shell_laptop::commands::export_sync_audit,
            sb_shell_laptop::commands::sync_conflict,
            sb_shell_laptop::commands::resolve_conflict,
            sb_shell_laptop::commands::sync_earlier_count,
            sb_shell_laptop::commands::enqueue_earlier_rides,
            sb_shell_laptop::commands::diagnostics,
            sb_shell_laptop::commands::export_diagnostics,
            sb_shell_laptop::commands::setup_state,
            sb_shell_laptop::commands::ask_permission,
            sb_shell_laptop::commands::complete_setup,
        ])
        .run(tauri::generate_context!());
    if let Err(error) = outcome {
        eprintln!("StatsBiker could not start: {error}");
        std::process::exit(1);
    }
}

#[cfg(not(feature = "shell"))]
fn main() {
    if print_version_if_asked() {
        return;
    }
    eprintln!("built without --features shell: there is no window in this build");
}
