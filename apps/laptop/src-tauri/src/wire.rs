//! The composition root.
//!
//! One function, one place, and the only place in the product that names a
//! concrete adapter. Everything downstream takes a port, so this file is the
//! whole of "what is plugged in" and the checker's layer table is the reason it
//! cannot move elsewhere.

use std::path::Path;

use sb_adapter_store::FileRideLog;
use sb_ports::{PortError, TrainerPort};

use crate::clock::SystemClock;

/// Everything a running shell needs. Deliberately owned, not borrowed: the
/// session borrows these for its lifetime and the shell lives longer.
pub struct Runtime {
    pub clock: SystemClock,
    pub log: FileRideLog,
    pub trainer: Box<dyn TrainerPort + Send>,
}

/// Build the graph. `data_dir` is the platform's application-data path; the
/// store adapter creates its own subdirectory and has no opinion beyond it.
pub fn wire(data_dir: impl AsRef<Path>) -> Result<Runtime, PortError> {
    let log = FileRideLog::open(data_dir.as_ref().join("rides"))?;
    Ok(Runtime {
        clock: SystemClock::new(),
        log,
        trainer: select_trainer(),
    })
}

/// The one `cfg` in the product that chooses an implementation.
fn select_trainer() -> Box<dyn TrainerPort + Send> {
    #[cfg(feature = "ble")]
    {
        Box::new(sb_adapter_ble::BleTrainer::new())
    }
    #[cfg(not(feature = "ble"))]
    {
        Box::new(sb_adapter_ble::NoRadio)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_graph_wires_without_a_radio_and_without_a_webview() {
        let dir = std::env::temp_dir().join(format!("sb-wire-{}", std::process::id()));
        let runtime = wire(&dir).expect("the store opens on an empty directory");
        assert!(dir.join("rides").is_dir());
        // No radio in this build: the port still answers, with a reason.
        let mut trainer = runtime.trainer;
        let err = trainer
            .scan(std::time::Duration::from_millis(1))
            .unwrap_err();
        assert!(matches!(err, PortError::Unavailable(_)) || cfg!(feature = "ble"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
