//! The three-tap path end to end (PLT-15, NFR-31, NFR-64): `Start workout` →
//! `Choose workout` → `GO` → session running, driven through the laptop
//! shell's composition root (`wire()`), its use cases and the deterministic
//! `sb-adapter-sim` trainer — no webview and no radio.
//!
//! Only the `sim` build has a trainer to ride against (Q9 = a). Without the
//! feature this target compiles to zero tests, so `cargo test --workspace` on
//! the default features still builds it.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::path::PathBuf;
use std::time::Duration;

use sb_app::pair;
use sb_domain::{DeviceState, Watt};
use sb_ports::RideLogPort;
use sb_shell_laptop::{SessionSettings, SessionState, wire};

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sb-three-tap-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn watts(value: u16) -> Watt {
    Watt::new(value).expect("in range")
}

#[test]
fn three_taps_reach_a_running_session_on_the_simulated_trainer() {
    let dir = DataDir::new("primary");
    let mut runtime = wire(&dir.0).expect("the shell wires at a cold start");

    // Precondition of §8.6 (DEV-11): the remembered trainer is connected and
    // ready before the first tap. The composition root's trainer is the
    // simulator because this target only builds with `--features sim`.
    let paired = pair(runtime.trainer.as_mut(), Duration::from_millis(50))
        .expect("the simulator is remembered and present");
    assert_eq!(paired.device.as_str(), "sim-trainer");
    assert!(paired.control, "the simulator is a controllable trainer");
    assert_eq!(runtime.trainer.state(), DeviceState::Ready);

    let mut flow = runtime.flow(SessionSettings::default());

    // Before the first tap: the chooser opens with the highlighted entry already
    // pre-selected (PLT-15). A fresh install highlights the first starter.
    assert_eq!(flow.state(), SessionState::Idle);
    let listing = flow.list_library();
    assert_eq!(listing.slots.len(), 4, "WKT-27: the four slots render");
    assert!(
        listing.slots.iter().all(|slot| slot.workouts.len() == 1),
        "WKT-24: one shipped starter per time slot"
    );
    let highlighted = flow
        .preselect_id()
        .expect("WKT-20/24: something is always highlighted");
    assert_eq!(highlighted.as_str(), "starter-vo2max-30-15");

    // Tap 1 `Start workout`: the chooser is open on the highlighted entry (the
    // listing above) — no selection yet and no target written.

    // Tap 2 `Choose`: confirm the highlighted entry — one tap, no scroll.
    let pre_ride = flow
        .choose(highlighted.as_str())
        .expect("the highlighted entry is in the library");
    assert_eq!(flow.state(), SessionState::Selected);
    assert_eq!(pre_ride.workout_id, highlighted);
    assert_eq!(pre_ride.plan.total_duration_s, 1_800, "the 30 min slot");
    assert_eq!(pre_ride.ftp, watts(200), "WKT-16: the 200 W default FTP");
    assert_eq!(pre_ride.start_scale_percent, 100);
    assert_eq!(pre_ride.effective_ftp, watts(200));
    assert_eq!(pre_ride.plan.blocks[0].label, "Warm-up");
    let selected = flow.snapshot();
    assert_eq!(selected.state, SessionState::Selected);
    assert_eq!(selected.ride_id, None, "no ride before GO");
    assert_eq!(selected.written_target_w, None, "no target before GO");

    // Tap 3 `GO`: the first block's target (the warm-up ramp starts at 55 % of
    // 200 W = 110 W) is written and acknowledged, and the session is running.
    let running = flow
        .go()
        .expect("GO reaches the trainer and starts the ride");
    assert_eq!(running.state, SessionState::Running);
    assert_eq!(running.state.as_str(), "running");
    assert_eq!(running.target_w, Some(watts(110)));
    assert_eq!(running.written_target_w, Some(watts(110)));
    assert_eq!(running.block_index, Some(0));
    assert!(running.enforcing, "the first target was acknowledged");
    assert!(!running.paused);
    let ride_id = running.ride_id.expect("GO opens the ride");

    // The ride runs: three deterministic samples come back from the simulator
    // at the accepted target and land in the shell's ride log.
    assert_eq!(flow.pump(3).expect("samples append"), 3);
    assert_eq!(flow.snapshot().samples, 3);
    let finished = flow.finish().expect("the ride finalises");
    assert_eq!(finished.ride, ride_id);
    assert_eq!(finished.last_seq, 3);
    drop(flow);

    let stored = runtime
        .log
        .read(&ride_id)
        .expect("the ride log reads the stored ride back");
    assert_eq!(stored.len(), 3);
    for (index, sample) in stored.iter().enumerate() {
        assert_eq!(sample.seq, index as u64 + 1);
        assert_eq!(sample.power, Some(watts(110)), "power follows the target");
        assert_eq!(sample.cadence_rpm, Some(90));
        assert_eq!(sample.heart_rate_bpm, Some(140));
    }
    assert!(
        dir.0.join("statsbiker.db").is_file(),
        "the ride is on disk in the one SQLite database under the data directory"
    );
    let record = runtime
        .log
        .read_record(&ride_id)
        .expect("the ride record reads back")
        .expect("the ride header was written when the ride opened");
    assert_eq!(record.header.ride_id, ride_id);
    assert_eq!(record.header.base_ftp_w, watts(200), "DATA-13: base FTP");
    assert_eq!(
        record.header.start_scale_n, 0,
        "DATA-13: stored start scale"
    );
    assert_eq!(record.header.step_count, 0);
    assert_eq!(record.header.effective_ftp_w, watts(200));
    assert_eq!(
        record.header.zone_model,
        sb_domain::ZONE_MODEL,
        "DATA-13: the zone model the ride used"
    );
    assert_eq!(record.header.max_hr_bpm, None, "Q19: no max HR in v0.1");
    assert_eq!(record.header.start_mode, sb_domain::ControlMode::Erg);
    assert_eq!(
        record.header.start_mode_source,
        sb_domain::StartModeSource::Carried
    );
    assert_eq!(record.samples.len(), 3);
}
