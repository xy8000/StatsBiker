# ADR-0001 — Rust core, Tauri v2 shell, web UI

**Status:** accepted (operator, 2026-12-04) · **Recorded:** 2026-12-13

## Context

The stack was decided by the operator before this baseline: a Rust core, a Tauri v2 shell and an HTML/CSS web UI. Slint and Dioxus were evaluated and rejected; the measurements and the defect that decided it are in `docs/requirements.md` §15 (stack table and "What the UI decision settles"). This ADR records the decision and what the architecture does with it — it does not re-argue it.

## Decision

1. The core is Rust. Domain, ports, use cases and the device adapter are one Cargo workspace (`crates/*`).
2. The UI is a web view in Tauri v2. The **shell crate is the only crate allowed to name `tauri`**; the UI receives DTOs through `sb-ipc` and never sees a domain or port type.
3. BLE lives in the Rust core, not in a Tauri plugin. That is why the plugin gap does not bite (§15).
4. Build order is desktop first, mobile later — which matches NFR-18's priority order: **Linux first** (the laptop client, priority 1, the first target built and tested — PLT-02), then **Android** (priority 2, the first mobile target — PLT-01), then **Windows** (priority 3); Google TV is the v0.6 TV client, iOS is deferred (priority 5) and macOS is not a target while no Mac exists. The same shell crate builds every target; a platform difference lives behind a port, never in the core (`README.md` §2.7). The shell's window is behind `--features shell`, so the core is testable on a machine with no webview, and `webkit2gtk` is a CI runner dependency, not a design one.

## Consequences

* The core cannot depend on the UI in any way; `sb-ipc` is the only permitted meeting point, and it may not be a dependency of a port (rule R1/R2).
* A second UI (the TV client, v0.6) reuses `sb-ipc` unchanged, because CAP-09 gives it no protocol logic and no local state.
* If the shell is ever replaced, `sb-shell-tauri` is the crate that changes; nothing below layer 4 moves.

## References

`docs/requirements.md` §15, §13.1 (platform coverage of `btleplug`), PLT-01, PLT-02, NFR-18; `README.md` §1, §2.7.
