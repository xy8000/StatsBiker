//! Tauri commands (feature `shell`).
//!
//! Thin by construction: a command parses an argument, calls one use case, and
//! returns a DTO from `sb-ipc`. No domain rule lives here, and no adapter is
//! named here — the composition root did that.
//!
//! At baseline the surface is the stateless half of W1: what this build can do,
//! and pairing a trainer. The live ride is added with W2 as a command group over
//! an owned ride thread; the slice it will drive is already proven in
//! `sb-app/tests/slice.rs`.

use std::time::Duration;

use sb_app::pair;
use sb_ipc::{CapabilitiesDto, PairedDto};
use tauri::State;

use crate::wire::{Runtime, wire};

/// The runtime the app was started with, held for the process lifetime.
pub struct AppState(pub std::sync::Mutex<Runtime>);

#[tauri::command]
pub fn capabilities() -> CapabilitiesDto {
    CapabilitiesDto {
        ble: cfg!(feature = "ble"),
        ant: false,
        platform: std::env::consts::OS.to_owned(),
    }
}

/// Scan, connect, request control. The UI renders the result; it never learns
/// what a `PortError` is.
#[tauri::command]
pub fn pair_trainer(state: State<'_, AppState>, timeout_ms: u64) -> Result<PairedDto, String> {
    let started = std::time::Instant::now();
    let mut guard = state
        .0
        .lock()
        .map_err(|_| "shell state poisoned".to_owned())?;
    let paired = pair(guard.trainer.as_mut(), Duration::from_millis(timeout_ms))
        .map_err(|e| e.to_string())?;
    Ok(PairedDto {
        device_id: paired.device.as_str().to_owned(),
        control: paired.control,
        power: paired.capabilities.power,
        cadence: paired.capabilities.cadence,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

/// Build the state the app is started with; used by `main` and by the test.
pub fn state(data_dir: std::path::PathBuf) -> Result<AppState, String> {
    let runtime = wire(&data_dir).map_err(|e| e.to_string())?;
    Ok(AppState(std::sync::Mutex::new(runtime)))
}
