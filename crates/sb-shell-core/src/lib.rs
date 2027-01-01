//! The shared shell library (layer 4, D-APK-2): the composition root, the
//! session owner, the device I/O lanes, the clock, the app start path, the
//! Tauri command surface and the one `run(context)` every app shell starts.
//!
//! Every app shell (`sb-shell-laptop` today, `sb-shell-phone` with PLT-01)
//! sits above this crate at layer 5 and adds only what is its own: the window
//! of its `tauri.conf.json`, the `tauri::generate_context!()` macro that reads
//! it and the platform entry point. Sharing the shell is this crate, not a
//! copy of `service.rs` — the `wire()` composition, the flow command service,
//! the 1 Hz tick thread, the device I/O lanes, the clock adapter, `Startup`,
//! the Tauri command forwarders (`commands.rs`, behind `--features shell`) and
//! [`run`] live here once.
//!
//! It is a library only: no binary target and no `tauri::generate_context!()`
//! (the macro resolves `tauri.conf.json` from the compiling app crate, D-APK-3)
//! and no window of its own. `--features sim` wires `sb-adapter-sim` with no
//! `sb-adapter-ble` and no `btleplug`; `--features ble` wires the radio; the
//! default build wires `NoTrainer` and `NoProbe` (PLT-12); `--features shell`
//! compiles the command forwarders and [`run`].

#![forbid(unsafe_code)]

pub mod build_info;
pub mod clock;
pub mod cluster;
#[cfg(feature = "shell")]
pub mod commands;
pub mod error_hook;
pub mod error_store;
pub mod io;
mod lane_runtime;
/// The Linux laptop's screen-awake control behind `ScreenAwakePort` (BE-101,
/// PLT-22, issue 659): the desktop session's D-Bus inhibition. Linux only —
/// the phone has its own bridge in `sb-adapter-android` and every other
/// desktop target keeps `NoScreenAwake` in `wire.rs`.
#[cfg(target_os = "linux")]
mod screen_awake;
pub mod service;
pub mod startup;
mod sync_runtime;
#[cfg(feature = "shell")]
pub mod window;
pub mod wire;

/// The one Tauri application every app shell shows (BE-89, D-APK-2/D-APK-3):
/// the dialog plugin, the bounded store start (`app.path().app_data_dir()` →
/// [`startup::Startup::open_bounded`], managed as [`commands::AppState`]) and
/// the single `generate_handler!` list of every command in [`commands`].
///
/// The `tauri::generate_context!()` stays in the app root, because the macro
/// resolves `tauri.conf.json` from the compiling crate's directory; the app
/// root passes its own context in and names its runtime (`tauri::Wry`).
#[cfg(feature = "shell")]
pub fn run<R: tauri::Runtime>(context: tauri::Context<R>) -> tauri::Result<()> {
    use tauri::Manager;

    // Issue 756: the process start instant the failed-start report and the
    // diagnostics export carry (`processUptimeMs`), marked before anything
    // else runs.
    build_info::mark_process_start();

    // PLT-10, DSN-09: the Rust panic hook is installed before anything can
    // panic — it writes `rust-panic-<epoch>.txt` into the error-report directory
    // (resolved in `setup` below) and chains to the previous hook. Never
    // installed in a test binary: this function is the only caller.
    error_hook::install_panic_hook();

    // `Builder::new()` rather than `Builder::default()`: with the `wry`
    // feature on, `Default` is implemented only for `Builder<Wry>` and would
    // pin the runtime; `new()` is generic over `R` and does what `default()`
    // does.
    tauri::Builder::<R>::new()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // PLT-10, DSN-09: the error-report directory is `<app_data_dir>/errors`
            // — the same directory the phone's Kotlin `SbApplication` writes
            // to — resolved once here (the panic hook reads the OnceLock; an
            // unset path is a silent no-op).
            let data_dir = app.path().app_data_dir();
            if let Ok(dir) = &data_dir {
                error_hook::set_error_dir(
                    dir.join(sb_adapter_export::error_reports::ERROR_DIR_NAME),
                );
                // PLT-25, issue 563: one launch breadcrumb line per process
                // start. The phone's Kotlin `SbApplication.onCreate` writes
                // the earliest one; this adds the shared shell's own line
                // when that line never landed, and is the laptop's only one.
                error_hook::record_launch_breadcrumb();
            }
            // #281/#282: never open the store on the main thread and never
            // abort with `.expect`. A slow or failed start is a readable
            // state the UI shows.
            let startup = match data_dir {
                Ok(dir) => startup::Startup::open_bounded(dir, startup::STARTUP_BUDGET),
                Err(error) => startup::Startup::Failed(sb_ipc::ErrorDto {
                    reason: None,
                    copy_key: None,
                    message: format!("the platform has no application data directory: {error}"),
                    retryable: false,
                }),
            };
            app.manage(error_store::ErrorReportsState::from_resolved_dir());
            // issue 563: the shell state exists BEFORE any webview can run.
            // Tauri's own `setup` creates the configured windows first
            // (`app.rs`: `for window_config in app.config().app.windows.iter()
            // .filter(|w| w.create)`), then runs this hook — so a window
            // configured with `create: true` lets the page load and send its
            // first `capabilities` invoke while `AppState` is not managed
            // yet. `State<'_, AppState>` then cannot resolve in the spawned
            // command task, and the cold first invoke dies without reaching
            // the command or answering the page. Every configured window
            // therefore carries `"create": false` (both `tauri.conf.json`
            // files; pinned by `tests/window_after_state.rs`) and is built
            // here, after the `manage` calls above: an early read then gets
            // `Startup::Opening` (waits at most `STARTUP_WAIT`, or answers
            // the retryable still-opening error) instead of a missing state.
            app.manage(commands::AppState(startup));
            for window in app.config().app.windows.clone() {
                tauri::WebviewWindowBuilder::from_config(app.handle(), &window)?.build()?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::capabilities,
            commands::scan_devices,
            commands::stop_scan,
            commands::pair_device,
            commands::forget_device,
            commands::devices_state,
            commands::device_readings,
            commands::home_state,
            commands::workout_library,
            commands::restore_starter_workouts,
            commands::import_workouts_now,
            commands::choose_workout,
            commands::set_repeats,
            commands::pre_ride_check,
            commands::go,
            commands::session_state,
            commands::pause,
            commands::resume,
            commands::next_block,
            commands::step_scale,
            commands::set_control_mode,
            commands::reopen_notice,
            commands::notice_action,
            commands::start_free_ride,
            commands::set_gear,
            commands::set_free_target,
            commands::finish_ride,
            commands::end_workout,
            commands::resolve_end_decision,
            commands::ride_summary,
            commands::ride_history,
            commands::ride_detail,
            commands::export_preview,
            commands::export_ride,
            commands::backup_preview,
            commands::restore_preview,
            commands::backup_store,
            commands::restore_backup,
            commands::schema_status,
            commands::rollback_schema,
            commands::connection_log_preview,
            commands::export_connection_log,
            commands::pick_export_destination,
            commands::pick_backup_file,
            commands::save_settings,
            commands::athlete_settings,
            commands::save_max_hr,
            commands::estimate_max_hr,
            commands::save_athlete_name,
            commands::retention_state,
            commands::retention_preview,
            commands::save_retention_policy,
            commands::delete_ride,
            commands::delete_rides,
            commands::delete_expired_rides,
            commands::duplicate_candidates,
            commands::merge_rides,
            commands::set_ftp,
            commands::set_source_priority,
            commands::set_device_role,
            commands::resume_unfinished_ride,
            commands::start_fresh,
            commands::sync_status,
            commands::set_sync_switch,
            commands::set_field_mapping,
            commands::set_athlete_value_direction,
            commands::accept_athlete_value_proposal,
            commands::decline_athlete_value_proposal,
            commands::sync_athlete_values,
            commands::set_credential,
            commands::probe_credential,
            commands::disconnect,
            commands::sync_now,
            commands::sync_rides,
            commands::repair_ride,
            commands::sync_audit,
            commands::sync_audit_preview,
            commands::export_sync_audit,
            commands::sync_conflict,
            commands::resolve_conflict,
            commands::sync_earlier_count,
            commands::enqueue_earlier_rides,
            commands::diagnostics,
            commands::export_diagnostics,
            commands::error_reports,
            commands::clear_error_reports,
            commands::export_error_reports,
            commands::record_boot_failure,
            commands::setup_state,
            commands::ask_permission,
            commands::open_permission_settings,
            commands::complete_setup,
            commands::set_screen_awake,
            commands::leave_app,
            commands::set_fullscreen,
            commands::cluster_state,
            commands::cluster_scan,
            commands::cluster_start_pairing,
            commands::cluster_cancel_pairing,
            commands::cluster_pair_with_code,
            commands::cluster_connect,
            commands::cluster_disconnect,
            commands::cluster_unpair,
        ])
        .run(context)
}
