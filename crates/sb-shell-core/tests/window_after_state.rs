//! issue 563 — the shell state exists before the webview can run.
//!
//! The operator finding (v0.1.26, cold start on the Pixel 9): the page loaded
//! in ~100 ms and sent its first `capabilities` invoke while `AppState` was
//! not managed yet, because Tauri's own `setup` creates the configured windows
//! first and runs the user hook after that. `State<'_, AppState>` could not
//! resolve inside the spawned command task and the cold first invoke died
//! without reaching the command — no answer, no error, only the UI deadline.
//!
//! `run()` cannot be compiled in the workspace test job (the `shell` feature
//! needs webkit2gtk / the Android toolchain, CI-only), so this guard pins the
//! two things that make the ordering hold, from their one source each:
//!
//! * every configured window of both app roots carries `"create": false`, so
//!   Tauri's `setup` creates no window before our hook runs;
//! * `run()` manages `commands::AppState` **before** it builds the windows —
//!   the window build loop sits after `app.manage(commands::AppState(...))`.

use serde_json::Value;

/// The shared shell entry point (the one `setup` hook every app shell runs).
const RUN_SOURCE: &str = include_str!("../src/lib.rs");

/// The two app roots' window configurations (`generate_context!()` reads them
/// from the app crate, so they are pinned here beside the ordering rule).
const CONFIGS: [(&str, &str); 2] = [
    (
        "apps/phone/src-tauri/tauri.conf.json",
        include_str!("../../../apps/phone/src-tauri/tauri.conf.json"),
    ),
    (
        "apps/laptop/src-tauri/tauri.conf.json",
        include_str!("../../../apps/laptop/src-tauri/tauri.conf.json"),
    ),
];

/// The body of `pub fn run` in `crates/sb-shell-core/src/lib.rs` — everything
/// after the signature (there is only this one `run` in the file).
fn run_body() -> &'static str {
    let start = RUN_SOURCE
        .find("pub fn run<R: tauri::Runtime>")
        .expect("sb-shell-core/src/lib.rs has the shared `run` entry point");
    &RUN_SOURCE[start..]
}

#[test]
fn no_configured_window_is_created_before_the_setup_hook_runs() {
    for (path, raw) in CONFIGS {
        let conf: Value = serde_json::from_str(raw).expect("tauri.conf.json is valid JSON");
        let windows = conf["app"]["windows"]
            .as_array()
            .unwrap_or_else(|| panic!("{path} declares app.windows as an array"));
        assert!(
            !windows.is_empty(),
            "{path} must declare the window the shell shows"
        );
        for window in windows {
            assert!(
                window.get("create") == Some(&Value::Bool(false)),
                "{path}: every window must carry \"create\": false — Tauri's setup \
                 creates `create: true` windows before the user hook manages AppState \
                 (issue 563); got {:?}",
                window.get("create")
            );
        }
    }
}

#[test]
fn the_shell_state_is_managed_before_the_window_is_built() {
    let run = run_body();
    let manage = run
        .find("app.manage(commands::AppState(startup))")
        .expect("run() manages the shell state as commands::AppState");
    let build = run
        .find("tauri::WebviewWindowBuilder::from_config(app.handle(), &window)")
        .expect("run() builds the configured window itself, in its setup hook");
    assert!(
        manage < build,
        "run() must manage commands::AppState BEFORE it builds the window \
         (manage at {manage}, window build at {build})"
    );
    // The window is really built (not just named): the builder answers a
    // window only through `.build()?`, and the loop walks every configured
    // window, so a window left out of the loop would never appear.
    let after_build = &run[build..];
    assert!(
        after_build.contains(".build()?"),
        "run() must finish the configured window with `.build()?`"
    );
    assert!(
        run[..build].contains("app.config().app.windows"),
        "the window build loop walks app.config().app.windows"
    );
    // `app.manage` for the shell state is the last state the first invoke
    // needs: nothing between the two calls may create a window either.
    let between = &run[manage..build];
    assert!(
        !between.contains("WebviewWindowBuilder") && !between.contains("from_config"),
        "no window may be created between app.manage(AppState) and the build loop"
    );
}
