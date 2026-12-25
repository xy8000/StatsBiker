# `apps/` — app roots

One directory per delivered client, each a thin layer-5 app root at
`apps/<device>/src-tauri` (Q2 = b, D-APK-2, BE-88). Every binary lives here;
`crates/` holds libraries only, and the shell code two apps share lives in the
shared shell library `crates/sb-shell-core` at layer 4.

| Directory | Crate | Release | State |
|---|---|---|---|
| `laptop/src-tauri` | `sb-shell-laptop` | v0.1+ | exists: the app root over `sb-shell-core` — `lib.rs` (`run()` over the shared `sb_shell_core::run(context)`), `main.rs`, Tauri window behind `--features shell` (the command surface lives in `sb-shell-core`, BE-89) |
| `phone/src-tauri` | `sb-shell-phone` | v0.1+ | exists: the Android app root over `sb-shell-core` — `lib.rs` (`run()` with `mobile_entry_point` over the shared `sb_shell_core::run(context)`), `main.rs` (desktop preview entry), `tauri.conf.json` (identifier `de.xy8000.statsbiker`, Q55 = c; `minSdkVersion 24`; no `version`, D-APK-5; `autoIncrementVersionCode: false`), `gen/android` (the Android project, committed as source — requirements §15, BE-92); the APK is built by the `android (apk, aarch64)` job (BE-91) |
| `tv/` | `sb-shell-tv` | v0.6 | reserved: display-only shell; no store, no radio (CAP-09) |
| `node/` | `sb-shell-node` | v0.5+ | reserved (Q11 = b): no crate until the cluster work; no `tauri`, no `ui` |

No app may depend on another app (architecture rule R2). Anything two apps
share belongs in `crates/` (the shell itself in `crates/sb-shell-core`) or
`ui/`. See
[`docs/planning/project-structure.md`](../docs/planning/project-structure.md)
and [`docs/architecture/README.md`](../docs/architecture/README.md).
