//! The shared shell library (layer 4, D-APK-2): the composition root, the
//! session owner, the device I/O lanes, the clock and the app start path.
//!
//! Every app shell (`sb-shell-laptop` today, `sb-shell-phone` with PLT-01)
//! sits above this crate at layer 5 and adds only what is its own: the window,
//! the Tauri command forwarders and the platform entry point. Sharing the
//! shell is this crate, not a copy of `service.rs` — the `wire()` composition,
//! the flow command service, the 1 Hz tick thread, the device I/O lanes, the
//! clock adapter and `Startup` live here once.
//!
//! It is a library only: no binary target, no `tauri::generate_context!()`
//! (the macro resolves `tauri.conf.json` from the compiling app crate, D-APK-3)
//! and no window. `--features sim` wires `sb-adapter-sim` with no
//! `sb-adapter-ble` and no `btleplug`; `--features ble` wires the radio; the
//! default build wires `NoTrainer` and `NoProbe` (PLT-12).

#![forbid(unsafe_code)]

pub mod clock;
pub mod io;
pub mod service;
pub mod startup;
pub mod wire;
