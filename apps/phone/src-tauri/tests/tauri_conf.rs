//! The phone shell configuration gate (BE-90, PLT-01, D-APK-3, D-APK-5, Q55 = c).
//!
//! `tauri.conf.json` is read by `generate_context!()` only when the `shell`
//! feature compiles (webkit2gtk / the Android toolchain, CI-only), so nothing
//! in the workspace test job would notice a wrong identifier, a stray
//! `version` or a `frontendDist` pointing away from `ui/dist`. This test pins
//! the configuration the acceptance criteria name, as text and as resolved
//! paths.

use std::path::{Component, Path, PathBuf};

use serde_json::Value;

/// The parsed phone shell configuration of this app root.
fn conf() -> Value {
    let raw = include_str!("../tauri.conf.json");
    serde_json::from_str(raw).expect("apps/phone/src-tauri/tauri.conf.json is valid JSON")
}

/// Resolve `rel` against `base` lexically (no filesystem access: `ui/dist` is
/// a gitignored build output and does not exist in every job).
fn resolve(base: &Path, rel: &str) -> PathBuf {
    let mut out = base.to_path_buf();
    for component in Path::new(rel).components() {
        match component {
            Component::ParentDir => {
                assert!(out.pop(), "path {rel:?} climbs above the filesystem root");
            }
            Component::CurDir => {}
            Component::Normal(part) => out.push(part),
            other => panic!("unexpected path component {other:?} in {rel:?}"),
        }
    }
    out
}

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn identity_is_the_operator_answer_q55_c_and_carries_no_version() {
    let conf = conf();
    assert_eq!(conf["productName"], "StatsBiker");
    assert_eq!(conf["identifier"], "de.xy8000.statsbiker");
    // D-APK-5: one version source, `[workspace.package] version`. A `version`
    // here would let `tauri-cli` write `tauri.properties` from a second number
    // and drift from Cargo.toml; the release job derives it instead.
    assert!(
        conf.get("version").is_none(),
        "tauri.conf.json must not carry a version (D-APK-5); got {:?}",
        conf.get("version")
    );
    // The crate inherits the workspace version (the same number).
    assert_eq!(env!("CARGO_PKG_VERSION"), workspace_version());
}

/// `[workspace.package] version` of the root Cargo.toml, read without a
/// TOML crate: the one line `version = "…"` inside that table.
fn workspace_version() -> String {
    let root = resolve(&crate_dir(), "../../..");
    let manifest = std::fs::read_to_string(root.join("Cargo.toml"))
        .expect("the workspace Cargo.toml is readable");
    let mut in_workspace_package = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_workspace_package = line == "[workspace.package]";
            continue;
        }
        if in_workspace_package && let Some(rest) = line.strip_prefix("version") {
            let rest = rest.trim_start();
            if let Some(value) = rest.strip_prefix('=') {
                return value.trim().trim_matches('"').to_owned();
            }
        }
    }
    panic!("[workspace.package] version not found in the root Cargo.toml");
}

#[test]
fn frontend_dist_resolves_to_the_one_ui_bundle() {
    let conf = conf();
    let dist = conf["build"]["frontendDist"]
        .as_str()
        .expect("build.frontendDist is a string");
    let resolved = resolve(&crate_dir(), dist);
    let root = resolve(&crate_dir(), "../../..");
    assert_eq!(
        resolved,
        resolve(&root, "ui/dist"),
        "frontendDist {dist:?} from apps/phone/src-tauri must resolve to <repo>/ui/dist"
    );
}

#[test]
fn dev_server_and_hooks_are_the_ui_scripts() {
    let conf = conf();
    assert_eq!(conf["build"]["devUrl"], "http://localhost:5173");
    let dev = &conf["build"]["beforeDevCommand"];
    assert_eq!(dev["script"], "npm run dev");
    let build = &conf["build"]["beforeBuildCommand"];
    assert_eq!(build["script"], "npm ci && npm run build");
    for hook in [dev, build] {
        let cwd = hook["cwd"].as_str().expect("hook cwd is a string");
        assert_eq!(
            resolve(&crate_dir(), cwd),
            resolve(&crate_dir(), "../../../ui"),
            "hook cwd {cwd:?} must resolve to <repo>/ui"
        );
    }
    // The Tauri CLI builds the window and nothing else: forcing `sim` or `ble`
    // here would make the two mutually exclusive adapters collide.
    let features = conf["build"]["features"]
        .as_array()
        .expect("build.features is an array");
    let features: Vec<&str> = features.iter().filter_map(Value::as_str).collect();
    assert_eq!(features, ["shell"]);
}

#[test]
fn window_globals_and_the_android_bundle_facts() {
    let conf = conf();
    // The UI's only Tauri transport reads window.__TAURI__; Tauri injects it
    // only with app.withGlobalTauri true.
    assert_eq!(conf["app"]["withGlobalTauri"], true);
    let windows = conf["app"]["windows"]
        .as_array()
        .expect("app.windows is an array");
    assert!(
        !windows.is_empty(),
        "the desktop preview needs a window in app.windows"
    );
    for window in windows {
        assert_eq!(window["title"], "StatsBiker");
        assert_eq!(window["minWidth"], 320, "the narrow phone width is 320px");
    }
    // The operator-fixed bundle facts: bundling stays off (the desktop preview
    // and `tauri android build --apk` produce the binary/APK themselves) and
    // Android API 24 is the floor (Tauri v2 / btleplug, D-APK-6).
    assert_eq!(conf["bundle"]["active"], false);
    assert_eq!(conf["bundle"]["android"]["minSdkVersion"], 24);
    // D-APK-5 / BE-92: no auto-increment — `gen/android/app/tauri.properties`
    // is derived per build by scripts/android-version.py and stays ignored.
    assert_eq!(conf["bundle"]["android"]["autoIncrementVersionCode"], false);
}

#[test]
fn every_declared_icon_is_committed() {
    let conf = conf();
    let icons = conf["bundle"]["icon"]
        .as_array()
        .expect("bundle.icon is an array");
    assert!(!icons.is_empty(), "bundle.icon must not be empty");
    for icon in icons {
        let rel = icon.as_str().expect("an icon path is a string");
        let path = crate_dir().join(rel);
        let meta = std::fs::metadata(&path).unwrap_or_else(|error| {
            panic!("icon {rel:?} is declared but not committed at {path:?}: {error}")
        });
        assert!(meta.len() > 0, "icon {rel:?} is empty");
    }
}
