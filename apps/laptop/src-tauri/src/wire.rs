//! The composition root.
//!
//! One function, one place, and the only place in the product that names a
//! concrete adapter. Everything downstream takes a port, so this file is the
//! whole of "what is plugged in" and the checker's layer table is the reason it
//! cannot move elsewhere.
//!
//! Cargo features choose the trainer adapter, and exactly one is compiled in:
//!
//! * `sim` — `sb_adapter_sim::SimTrainer` (NFR-26, Q9 = a): the graph then
//!   carries neither `sb-adapter-ble` nor `btleplug`;
//! * `ble` — `sb_adapter_ble::BleTrainer`, the radio, carried into the adapter;
//! * neither — `NoTrainer`, which answers every call with `Unavailable`
//!   (PLT-12).

#[cfg(all(feature = "ble", feature = "sim"))]
compile_error!(
    "features `ble` and `sim` are mutually exclusive: the shell wires exactly one trainer adapter"
);

use std::path::Path;
use std::sync::Arc;

use sb_adapter_store::SqliteStore;
use sb_app::{SessionSettings, WorkoutFlow, WorkoutLibrary};
use sb_ports::{ClockPort, PortError, TrainerPort};

use crate::clock::SystemClock;

/// Everything a running shell needs. Deliberately owned, not borrowed: the
/// session borrows these for its lifetime and the shell lives longer.
///
/// The clock is an `Arc` behind the port so a test can keep a handle on an
/// advance-by-hand clock while the shell owns the same instance (BE-06, BE-08:
/// no wall clock in the flow tests).
pub struct Runtime {
    pub clock: Arc<dyn ClockPort + Send + Sync>,
    pub log: SqliteStore,
    pub trainer: Box<dyn TrainerPort + Send>,
    /// The workout library the three-tap flow lists and chooses from. It is
    /// owned here so the shell is the one composition root that decides where
    /// templates come from; the starter library ships with the app (WKT-24).
    pub library: WorkoutLibrary,
}

impl Runtime {
    /// Borrow the runtime for one three-tap flow: list → choose → GO
    /// (PLT-15). The flow keeps its selection and running session on the
    /// caller's stack, so the shell can hold one per window/session without
    /// any adapter type crossing the application boundary.
    pub fn flow(&mut self, settings: SessionSettings) -> WorkoutFlow<'_> {
        let library = self.library.clone();
        WorkoutFlow::new(
            self.trainer.as_mut(),
            &mut self.log,
            self.clock.as_ref(),
            library,
            settings,
        )
    }
}

/// Build the graph. `data_dir` is the platform's application-data path; the
/// store adapter opens `<data_dir>/statsbiker.db` and has no opinion beyond it.
pub fn wire(data_dir: impl AsRef<Path>) -> Result<Runtime, PortError> {
    // One database under the data dir holds the settings and the ride record
    // (BE-01, BE-03, Q20/ADR-0007); there is no separate rides directory.
    let log = SqliteStore::open_in_data_dir(data_dir.as_ref())?;
    Ok(Runtime {
        clock: Arc::new(SystemClock::new()),
        log,
        trainer: select_trainer(),
        library: WorkoutLibrary::starter(),
    })
}

/// The one `cfg` in the product that chooses an implementation.
fn select_trainer() -> Box<dyn TrainerPort + Send> {
    #[cfg(feature = "ble")]
    {
        Box::new(sb_adapter_ble::BleTrainer::new())
    }
    #[cfg(all(feature = "sim", not(feature = "ble")))]
    {
        Box::new(sb_adapter_sim::SimTrainer::new())
    }
    #[cfg(not(any(feature = "ble", feature = "sim")))]
    {
        Box::new(NoTrainer)
    }
}

/// A build with neither `ble` nor `sim`: the port still answers, with a reason
/// (PLT-12), so a build without a trainer is a labelled capability rather than
/// a panic. It lives here instead of reusing `sb_adapter_ble::NoRadio` because
/// this build carries no `sb-adapter-ble` at all — that is what keeps the radio
/// crate and its stack out of the default build and out of `--features sim`.
#[cfg(not(any(feature = "ble", feature = "sim")))]
struct NoTrainer;

#[cfg(not(any(feature = "ble", feature = "sim")))]
impl TrainerPort for NoTrainer {
    fn scan(
        &mut self,
        _wait: std::time::Duration,
    ) -> Result<Vec<sb_ports::DiscoveredTrainer>, PortError> {
        Err(no_trainer())
    }

    fn connect(&mut self, _id: &sb_domain::DeviceId) -> Result<sb_ports::Capabilities, PortError> {
        Err(no_trainer())
    }

    fn request_control(&mut self) -> Result<(), PortError> {
        Err(no_trainer())
    }

    fn set_target(&mut self, _target: sb_domain::Watt) -> Result<sb_ports::Ack, PortError> {
        Err(no_trainer())
    }

    fn release(&mut self) -> Result<(), PortError> {
        Err(no_trainer())
    }

    fn set_resistance(
        &mut self,
        _percent: sb_domain::ResistancePercent,
    ) -> Result<sb_ports::Ack, PortError> {
        Err(no_trainer())
    }

    fn state(&self) -> sb_domain::DeviceState {
        sb_domain::DeviceState::Closed
    }

    fn poll_sample(
        &mut self,
        _wait: std::time::Duration,
    ) -> Result<Option<sb_ports::SampleTick>, PortError> {
        Ok(None)
    }

    fn disconnect(&mut self) -> Result<(), PortError> {
        Ok(())
    }
}

#[cfg(not(any(feature = "ble", feature = "sim")))]
fn no_trainer() -> PortError {
    PortError::Unavailable("this build has no trainer adapter (features `ble` and `sim` are off)")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("sb-wire-{tag}-{}", std::process::id()))
    }

    #[test]
    fn the_graph_wires_without_a_radio_and_without_a_webview() {
        let dir = temp_dir("default");
        let mut runtime = wire(&dir).expect("the store opens on an empty directory");
        assert!(dir.join("statsbiker.db").is_file());
        let scanned = runtime.trainer.scan(std::time::Duration::from_millis(1));

        // What the trainer port answers is the build's feature, not the machine's:
        // the simulator advertises its one device, a radio build may find nothing
        // on a runner with no device, and a build with neither says so.
        #[cfg(feature = "ble")]
        let _ = scanned;

        #[cfg(all(feature = "sim", not(feature = "ble")))]
        {
            let found = scanned.expect("the simulated trainer answers a scan");
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].id.as_str(), sb_adapter_sim::DEFAULT_DEVICE_ID);
            assert_eq!(found[0].name, sb_adapter_sim::DEFAULT_NAME);
        }

        #[cfg(not(any(feature = "ble", feature = "sim")))]
        {
            let err = scanned.expect_err("a build with no trainer adapter says so");
            assert!(matches!(err, PortError::Unavailable(_)));
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The `sim` build wires the simulator through the same composition root a
    /// window uses, with no webview and no radio (NFR-26, NFR-64).
    #[cfg(all(feature = "sim", not(feature = "ble")))]
    #[test]
    fn the_sim_build_pairs_against_the_simulated_trainer() {
        let dir = temp_dir("sim");
        let mut runtime = wire(&dir).expect("the store opens on an empty directory");

        let found = runtime
            .trainer
            .scan(std::time::Duration::from_millis(1))
            .expect("the simulator answers a scan");
        drive_pair_calls(&mut runtime.trainer, &found[0].id);

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Connect, take control and accept one target — the port calls pairing makes,
    /// without a use case in between, so a broken wiring shows up here first.
    #[cfg(all(feature = "sim", not(feature = "ble")))]
    fn drive_pair_calls(trainer: &mut Box<dyn TrainerPort + Send>, id: &sb_domain::DeviceId) {
        let capabilities = trainer.connect(id).expect("the simulator connects");
        assert!(capabilities.power);
        trainer
            .request_control()
            .expect("the simulator takes control");
        let target = sb_domain::Watt::new(200).expect("200 W is in range");
        let ack = trainer
            .set_target(target)
            .expect("the simulator accepts a target");
        assert_eq!(ack.at.as_millis(), 0);
    }
}
