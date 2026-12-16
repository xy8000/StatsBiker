# `apps/` — composition roots

One directory per delivered client, each a thin layer-4 crate at
`apps/<device>/src-tauri` (Q2 = b). Every binary and every composition root
lives here; `crates/` holds libraries only.

| Directory | Crate | Release | State |
|---|---|---|---|
| `laptop/src-tauri` | `sb-shell-laptop` | v0.1+ | exists: composition root, commands, `SystemClock`, Tauri window behind `--features shell` |
| `phone/` | `sb-shell-phone` | v0.1+ | reserved: `src-tauri` lands with the Android shell (PLT-01, PLT-22) |
| `tv/` | `sb-shell-tv` | v0.6 | reserved: display-only shell; no store, no radio (CAP-09) |
| `node/` | `sb-shell-node` | v0.5+ | reserved (Q11 = b): no crate until the cluster work; no `tauri`, no `ui` |

No app may depend on another app (architecture rule R2). Anything two apps
share belongs in `crates/` or `ui/`. See
[`docs/planning/project-structure.md`](../docs/planning/project-structure.md)
and [`docs/architecture/README.md`](../docs/architecture/README.md).
