//! The three `TrainerPort` contracts over the real BLE adapter logic and the
//! in-memory fake radio (BE-45, D-BLE-2, PLT-18, NFR-56).
//!
//! Every point runs against `BleTrainer` itself — discovery, capability
//! classification, control writes, notification decoding, `SourceId(device,
//! metric)` multiplexing and `PortError` mapping — with only the radio
//! transport replaced.

use sb_adapter_ble::{BleTrainer, FakeRadio};
use sb_testkit::{read_only_trainer_contract, sensor_port_contract, trainer_port_contract};

#[test]
fn the_ble_trainer_passes_the_trainer_port_contract() {
    trainer_port_contract(|| Box::new(BleTrainer::with_radio(Box::new(FakeRadio::trainer()))));
}

#[test]
fn the_ble_sensors_pass_the_sensor_port_contract() {
    sensor_port_contract(|| Box::new(BleTrainer::with_radio(Box::new(FakeRadio::with_sensors()))));
}

#[test]
fn the_read_only_ble_trainer_passes_the_dev_01_contract() {
    read_only_trainer_contract(|| {
        Box::new(BleTrainer::with_radio(Box::new(
            FakeRadio::read_only_trainer(),
        )))
    });
}
