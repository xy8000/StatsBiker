//! The simulator runs the `TrainerPort` contract (NFR-56, PLT-18) and its
//! DEV-02 sensor entry, so the radio-free adapter is held to the same points
//! as the BLE link and a change to the port cannot pass CI untested.

use sb_adapter_sim::{SimSensorKind, SimTrainer};
use sb_testkit::{sensor_port_contract, trainer_port_contract};

/// A trainer plus one sensor of each DEV-02 kind: heart rate, cycling power
/// and cycling speed and cadence (which delivers cadence and speed).
fn sim_with_sensors() -> SimTrainer {
    SimTrainer::new()
        .with_sensor("sim-hr", SimSensorKind::HeartRate { bpm: 152 })
        .with_sensor("sim-power", SimSensorKind::Power { watts: 240 })
        .with_sensor(
            "sim-csc",
            SimSensorKind::SpeedCadence {
                cadence_rpm: 88,
                speed_kmh: 34,
            },
        )
}

#[test]
fn the_sim_trainer_passes_the_trainer_port_contract() {
    trainer_port_contract(|| Box::new(SimTrainer::new()));
}

#[test]
fn the_sim_sensors_pass_the_sensor_port_contract() {
    sensor_port_contract(|| Box::new(sim_with_sensors()));
}
