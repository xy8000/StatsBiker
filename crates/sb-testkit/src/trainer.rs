//! The `TrainerPort` contract (PLT-18, NFR-56) and its DEV-02 sensor entry.
//!
//! [`trainer_port_contract`] is the suite every adapter runs against its real
//! link: the simulator calls it from `crates/sb-adapter-sim/tests/
//! trainer_contract.rs`, and the BLE adapter is held to the same points on
//! hardware (its payload parsers and role classification run without a radio
//! in `sb-adapter-ble`'s unit tests). [`sensor_port_contract`] is the entry
//! BE-13 adds for DEV-02: read-only sensors connected independently of the
//! trainer, reading under `SourceId(device, metric)`; its fifth point holds
//! the port to the per-device disconnect (DEV-11, DEV-04): one forgotten
//! device loses its link, every other link keeps streaming.
//!
//! Both suites take a `fresh` factory. Every point runs on its own port, so
//! the checks do not depend on order, and the fixture contract is:
//!
//! * `trainer_port_contract`: `scan` advertises exactly one controllable
//!   peripheral — the trainer — which accepts control and ERG targets.
//! * `sensor_port_contract`: `scan` advertises that one controllable trainer
//!   plus read-only peripherals that together deliver the four DEV-02
//!   metrics: heart rate, power, cadence and speed.

use std::collections::HashSet;
use std::time::Duration;

use sb_domain::{DeviceId, DeviceState, GearLevel, Metric, SourceId, Watt};
use sb_ports::{
    DeviceKind, DiscoveredTrainer, MissingCharacteristic, MissingCharacteristics, PortError,
    SampleTick, TrainerPort,
};

/// Zero wait: the contract never blocks a test on a clock. The caller owns
/// the cadence (a 1 Hz tick in the shell), exactly like `poll_sample`'s doc.
const NOW: Duration = Duration::ZERO;

fn watt(value: u16) -> Watt {
    Watt::new(value).expect("the contract uses an in-range watt value")
}

fn discover(port: &mut dyn TrainerPort) -> Vec<DiscoveredTrainer> {
    let found = port.scan(NOW).expect("scan succeeds");
    assert!(
        !found.is_empty(),
        "scan advertises at least the trainer of the fixture"
    );
    let ids: HashSet<&DeviceId> = found.iter().map(|device| &device.id).collect();
    assert_eq!(
        ids.len(),
        found.len(),
        "every discovered peripheral has its own DeviceId: {found:?}"
    );
    for device in &found {
        assert!(
            !device.name.is_empty(),
            "every discovered peripheral carries a display name: {device:?}"
        );
        assert!(
            device.rssi.is_some(),
            "every discovered peripheral carries a link signal value (BE-46): {device:?}"
        );
    }
    found
}

/// The one controllable peripheral of the fixture — the trainer (DEV-01).
fn trainer_of(found: &[DiscoveredTrainer]) -> DeviceId {
    let controllable: Vec<&DiscoveredTrainer> =
        found.iter().filter(|device| device.controllable).collect();
    assert_eq!(
        controllable.len(),
        1,
        "the fixture advertises exactly one controllable trainer: {found:?}"
    );
    assert_eq!(
        controllable[0].kind,
        DeviceKind::Trainer,
        "the controllable peripheral is discovered as a trainer (BE-46): {found:?}"
    );
    controllable[0].id.clone()
}

fn sensors_of(found: &[DiscoveredTrainer], trainer: &DeviceId) -> Vec<DeviceId> {
    found
        .iter()
        .filter(|device| device.id != *trainer)
        .map(|device| device.id.clone())
        .collect()
}

/// Drain at most `polls` readings. `Ok(None)` is a fact of the link, not a
/// failure, so the drain counts it and goes on; an error is a failed point.
fn drain(port: &mut dyn TrainerPort, polls: usize) -> Vec<SampleTick> {
    let mut ticks = Vec::new();
    for _ in 0..polls {
        match port.poll_sample(NOW) {
            Ok(Some(tick)) => ticks.push(tick),
            Ok(None) => {}
            Err(error) => panic!("poll_sample failed while draining readings: {error:?}"),
        }
    }
    ticks
}

/// A sensor reading carries exactly the metric its `SourceId` names: the
/// value field for that metric is set and the other three are absent (DEV-02
/// delivers one reading per metric — the trainer's combined FTMS tick is the
/// exception and belongs to the base contract).
fn assert_sensor_reading(tick: &SampleTick) {
    let exact = match tick.source.metric {
        Metric::Power => {
            tick.power.is_some()
                && tick.cadence_rpm.is_none()
                && tick.heart_rate_bpm.is_none()
                && tick.speed_kmh.is_none()
        }
        Metric::Cadence => {
            tick.power.is_none()
                && tick.cadence_rpm.is_some()
                && tick.heart_rate_bpm.is_none()
                && tick.speed_kmh.is_none()
        }
        Metric::HeartRate => {
            tick.power.is_none()
                && tick.cadence_rpm.is_none()
                && tick.heart_rate_bpm.is_some()
                && tick.speed_kmh.is_none()
        }
        Metric::Speed => {
            tick.power.is_none()
                && tick.cadence_rpm.is_none()
                && tick.heart_rate_bpm.is_none()
                && tick.speed_kmh.is_some()
        }
    };
    assert!(
        exact,
        "a sensor tick carries exactly the metric its SourceId names: {tick:?}"
    );
}

/// The `TrainerPort` contract: discovery, control, ERG targets, readings and
/// disconnect, through the port only (NFR-56, PLT-18).
pub fn trainer_port_contract(mut fresh: impl FnMut() -> Box<dyn TrainerPort>) {
    // 1. Discovery names the trainer and marks only it controllable.
    {
        let mut port = fresh();
        let found = discover(&mut *port);
        let trainer = trainer_of(&found);
        assert!(
            found
                .iter()
                .any(|device| device.id == trainer && device.controllable),
            "the trainer is listed with its own id"
        );
    }

    // 2. Connect moves the port to Ready and reports the trainer capability.
    {
        let mut port = fresh();
        let trainer = trainer_of(&discover(&mut *port));
        let capabilities = port.connect(&trainer).expect("connect the trainer");
        assert!(
            capabilities.control,
            "the controllable trainer accepts ERG targets (PLT-12)"
        );
        assert_eq!(port.state(), DeviceState::Ready);
        assert!(
            port.linked_devices().contains(&trainer),
            "the connected trainer is listed as linked (HR-Tracker #236)"
        );
    }

    // 3. Control, target, release and the SIM gear write succeed on the
    //    link the trainer holds (WKT-26, operator decision 2026-12-23).
    {
        let mut port = fresh();
        let trainer = trainer_of(&discover(&mut *port));
        port.connect(&trainer).expect("connect the trainer");
        port.request_control()
            .expect("FTMS control is granted on the trainer");
        port.set_target(watt(200))
            .expect("an in-range ERG target is accepted");
        port.release().expect("release stops the setpoint");
        let gear = GearLevel::new(5).expect("gear 5 is in range");
        port.set_gear(gear)
            .expect("the fixture trainer accepts a SIM gear write");
    }

    // 4. An unknown device is NotFound and never leaves the port Ready.
    {
        let mut port = fresh();
        let found = discover(&mut *port);
        let unknown = DeviceId::new("sb-contract-no-such-device");
        assert!(!found.iter().any(|device| device.id == unknown));
        let error = port
            .connect(&unknown)
            .expect_err("an unknown device cannot connect");
        assert!(
            matches!(error, PortError::NotFound(_)),
            "an unknown device is NotFound, got {error:?}"
        );
        assert_ne!(
            port.state(),
            DeviceState::Ready,
            "a failed connect does not leave the port ready"
        );
    }

    // 5. Readings arrive under the trainer's own SourceId(device, Power) and
    //    carry the accepted target.
    {
        let mut port = fresh();
        let found = discover(&mut *port);
        let trainer = trainer_of(&found);
        port.connect(&trainer).expect("connect the trainer");
        port.request_control().expect("request control");
        port.set_target(watt(200)).expect("set the 200 W target");
        let ticks = drain(&mut *port, 16);
        assert!(
            !ticks.is_empty(),
            "a connected trainer delivers a reading within 16 polls"
        );
        for tick in &ticks {
            assert!(
                found.iter().any(|device| device.id == tick.source.device),
                "every tick names a discovered device: {tick:?}"
            );
        }
        let trainer_ticks: Vec<&SampleTick> = ticks
            .iter()
            .filter(|tick| tick.source.device == trainer)
            .collect();
        assert!(
            !trainer_ticks.is_empty(),
            "the trainer's readings arrive under its own device id"
        );
        assert!(
            trainer_ticks
                .iter()
                .any(|tick| tick.source == SourceId::new(trainer.clone(), Metric::Power)),
            "the trainer's reading is the power metric (SourceId(device, Power)): {trainer_ticks:?}"
        );
        assert!(
            trainer_ticks
                .iter()
                .any(|tick| tick.power == Some(watt(200))),
            "the reading carries the accepted 200 W target: {trainer_ticks:?}"
        );
    }

    // 6. Disconnect closes the link: no stream and no write any more.
    {
        let mut port = fresh();
        let trainer = trainer_of(&discover(&mut *port));
        port.connect(&trainer).expect("connect the trainer");
        port.set_target(watt(150)).expect("set the 150 W target");
        port.disconnect().expect("disconnect");
        assert_eq!(port.state(), DeviceState::Closed);
        assert!(
            matches!(port.poll_sample(NOW), Err(PortError::Disconnected(_))),
            "a disconnected port has no reading stream"
        );
        assert!(
            matches!(port.set_target(watt(150)), Err(PortError::Disconnected(_))),
            "a disconnected trainer accepts no target"
        );
        assert!(
            port.linked_devices().is_empty(),
            "a disconnected port holds no link (HR-Tracker #236)"
        );
        assert_eq!(port.state(), DeviceState::Closed);
    }
}

/// The DEV-01 / BE-14 read-only trainer contract: discover, connect, label,
/// refuse every control write with the labelled reason and keep recording.
pub fn read_only_trainer_contract(mut fresh: impl FnMut() -> Box<dyn TrainerPort>) {
    let mut port = fresh();
    let found = discover(&mut *port);
    assert_eq!(
        found.len(),
        1,
        "the read-only fixture advertises exactly the trainer: {found:?}"
    );
    let trainer = &found[0];
    assert_eq!(
        trainer.kind,
        DeviceKind::Trainer,
        "the read-only trainer is still discovered as a trainer (BE-46)"
    );
    assert!(
        !trainer.controllable,
        "a trainer without Control Point is discovered read-only (DEV-01)"
    );

    let capabilities = port
        .connect(&trainer.id)
        .expect("a read-only trainer still connects");
    assert!(
        !capabilities.control,
        "DEV-01: the read-only trainer reports control = false"
    );
    assert!(
        capabilities
            .missing
            .contains(MissingCharacteristics::CONTROL_POINT),
        "the missing Control Point is reported (DEV-01): {capabilities:?}"
    );
    let reason = capabilities
        .read_only_reason()
        .expect("a read-only trainer carries the labelled reason");
    assert_eq!(reason, MissingCharacteristic::ControlPoint.reason());
    assert_eq!(port.state(), DeviceState::Ready);

    assert_eq!(
        port.request_control(),
        Err(PortError::Unsupported(reason)),
        "Request Control is refused with the labelled reason"
    );
    assert_eq!(
        port.set_target(watt(200)),
        Err(PortError::Unsupported(reason)),
        "an ERG target is refused with the labelled reason"
    );
    assert_eq!(
        port.release(),
        Err(PortError::Unsupported(reason)),
        "release is refused with the labelled reason"
    );
    assert_eq!(
        port.set_gear(GearLevel::new(4).expect("in range")),
        Err(PortError::Unsupported(reason)),
        "a SIM gear write is refused with the labelled reason"
    );

    let ticks = drain(&mut *port, 16);
    assert!(
        !ticks.is_empty(),
        "recordings still flow on a read-only trainer (DEV-01)"
    );
    for tick in &ticks {
        assert_eq!(tick.source.device, trainer.id);
    }
    port.disconnect().expect("disconnect");
    assert_eq!(port.state(), DeviceState::Closed);
}

/// The DEV-02 entry of the port contract: read-only sensors connect
/// independently of the trainer and deliver their readings through
/// `poll_sample` under `SourceId(device, metric)`.
pub fn sensor_port_contract(mut fresh: impl FnMut() -> Box<dyn TrainerPort>) {
    // 1. Scan marks every sensor read-only and keeps the trainer controllable.
    {
        let mut port = fresh();
        let found = discover(&mut *port);
        let trainer = trainer_of(&found);
        let sensors: Vec<&DiscoveredTrainer> =
            found.iter().filter(|device| device.id != trainer).collect();
        assert!(
            !sensors.is_empty(),
            "the sensor fixture advertises read-only peripherals beside the trainer"
        );
        for sensor in &sensors {
            assert!(
                !sensor.controllable,
                "a sensor is a read-only peripheral: {sensor:?}"
            );
            assert!(
                sensor.kind != DeviceKind::Trainer,
                "a sensor is never discovered as a trainer (BE-46): {sensor:?}"
            );
        }
        for expected in [
            DeviceKind::HeartRate,
            DeviceKind::CyclingPower,
            DeviceKind::SpeedCadence,
        ] {
            assert!(
                sensors.iter().any(|sensor| sensor.kind == expected),
                "the sensor fixture advertises a {expected:?} peripheral (BE-46): {sensors:?}"
            );
        }
    }

    // 2. A sensor connects beside the trainer and leaves the trainer link
    //    intact: control and setpoint writes still go to the trainer.
    {
        let mut port = fresh();
        let found = discover(&mut *port);
        let trainer = trainer_of(&found);
        let sensor = sensors_of(&found, &trainer)
            .into_iter()
            .next()
            .expect("the fixture advertises a sensor");
        port.connect(&trainer).expect("connect the trainer");
        port.request_control().expect("request control");
        port.set_target(watt(210)).expect("set the 210 W target");
        let capabilities = port
            .connect(&sensor)
            .expect("connect the sensor beside the trainer");
        assert!(
            !capabilities.control,
            "a sensor is never controllable (DEV-02, PLT-12)"
        );
        assert_eq!(port.state(), DeviceState::Ready);
        port.request_control()
            .expect("the trainer still holds control after a sensor connected");
        assert!(
            port.linked_devices().contains(&trainer) && port.linked_devices().contains(&sensor),
            "trainer and sensor are both listed as linked (HR-Tracker #236)"
        );
        port.set_target(watt(220))
            .expect("the trainer still accepts a setpoint after a sensor connected");
        port.release().expect("release still reaches the trainer");
        port.set_gear(GearLevel::new(3).expect("in range"))
            .expect("a SIM gear write still reaches the trainer");
    }

    // 3. A sensor-only session reads but cannot be controlled: no trainer, no
    //    control and no setpoint, and every reading is a sensor's own.
    {
        let mut port = fresh();
        let found = discover(&mut *port);
        let trainer = trainer_of(&found);
        let sensors = sensors_of(&found, &trainer);
        for sensor in &sensors {
            let capabilities = port
                .connect(sensor)
                .expect("a sensor connects with no trainer present");
            assert!(
                !capabilities.control,
                "a sensor reports no control capability"
            );
            assert_eq!(port.state(), DeviceState::Ready);
        }
        for sensor in &sensors {
            assert!(
                port.linked_devices().contains(sensor),
                "a connected sensor is listed as linked (HR-Tracker #236)"
            );
        }
        let control = port.request_control();
        assert!(
            control.is_err(),
            "with no trainer connected control is refused, got {control:?}"
        );
        let target = port.set_target(watt(200));
        assert!(
            target.is_err(),
            "a sensor accepts no setpoint, got {target:?}"
        );
        let ticks = drain(&mut *port, 32);
        assert!(
            !ticks.is_empty(),
            "connected sensors deliver readings without a trainer"
        );
        for tick in &ticks {
            assert_ne!(
                tick.source.device, trainer,
                "no trainer is connected, so no trainer tick arrives: {tick:?}"
            );
            assert!(
                sensors.contains(&tick.source.device),
                "the tick names a connected sensor: {tick:?}"
            );
            assert_sensor_reading(tick);
        }
    }

    // 4. Every DEV-02 metric — heart rate, power, cadence and speed — arrives
    //    under SourceId(sensor, metric) while the trainer keeps streaming.
    {
        let mut port = fresh();
        let found = discover(&mut *port);
        let trainer = trainer_of(&found);
        let sensors = sensors_of(&found, &trainer);
        port.connect(&trainer).expect("connect the trainer");
        for sensor in &sensors {
            port.connect(sensor)
                .expect("connect every sensor beside the trainer");
        }
        port.set_target(watt(180)).expect("set the 180 W target");
        let ticks = drain(&mut *port, 64);
        let sensor_ticks: Vec<&SampleTick> = ticks
            .iter()
            .filter(|tick| sensors.contains(&tick.source.device))
            .collect();
        assert!(
            !sensor_ticks.is_empty(),
            "sensors deliver readings while the trainer streams"
        );
        for tick in &sensor_ticks {
            assert_sensor_reading(tick);
        }
        for metric in [
            Metric::HeartRate,
            Metric::Power,
            Metric::Cadence,
            Metric::Speed,
        ] {
            assert!(
                sensor_ticks.iter().any(|tick| tick.source.metric == metric),
                "a sensor delivers the {metric:?} metric under SourceId(sensor, metric): {sensor_ticks:?}"
            );
        }
        assert!(
            ticks
                .iter()
                .any(|tick| tick.source.device == trainer && tick.power == Some(watt(180))),
            "the trainer keeps delivering its own reading while the sensors stream: {ticks:?}"
        );
    }

    // 5. Per-device disconnect (DEV-11, DEV-04): a disconnect names one device
    //    and drops its link only. The other links keep streaming, the port
    //    stays ready and the trainer still accepts setpoints; a repeat call
    //    for a gone id is a no-op; forgetting the trainer leaves the sensors
    //    streaming and only the last link closing the port.
    {
        let mut port = fresh();
        let found = discover(&mut *port);
        let trainer = trainer_of(&found);
        let sensors = sensors_of(&found, &trainer);
        port.connect(&trainer).expect("connect the trainer");
        for sensor in &sensors {
            port.connect(sensor)
                .expect("connect every sensor beside the trainer");
        }
        port.request_control().expect("request control");
        port.set_target(watt(170)).expect("set the 170 W target");

        let forgotten = sensors[0].clone();
        port.disconnect_device(&forgotten)
            .expect("disconnect one peripheral");
        assert!(
            !port.linked_devices().contains(&forgotten),
            "the forgotten peripheral is no longer linked: {:?}",
            port.linked_devices()
        );
        assert!(
            port.linked_devices().contains(&trainer),
            "the trainer stays linked when another peripheral is forgotten: {:?}",
            port.linked_devices()
        );
        for sensor in &sensors[1..] {
            assert!(
                port.linked_devices().contains(sensor),
                "the other sensors stay linked: {:?}",
                port.linked_devices()
            );
        }
        assert_eq!(
            port.state(),
            DeviceState::Ready,
            "the port stays ready while links are up"
        );
        port.set_target(watt(175))
            .expect("the trainer still accepts a setpoint");
        let ticks = drain(&mut *port, 64);
        assert!(
            ticks
                .iter()
                .any(|tick| tick.source.device == trainer && tick.power == Some(watt(175))),
            "the trainer keeps streaming after another peripheral was forgotten: {ticks:?}"
        );
        assert!(
            ticks.iter().all(|tick| tick.source.device != forgotten),
            "the forgotten peripheral delivers no reading: {ticks:?}"
        );
        port.disconnect_device(&forgotten)
            .expect("a repeat disconnect of a gone id is a no-op");

        // Forgetting the trainer leaves the sensors streaming.
        port.disconnect_device(&trainer)
            .expect("disconnect the trainer");
        assert!(
            port.linked_devices().iter().all(|id| id != &trainer),
            "the trainer is no longer linked: {:?}",
            port.linked_devices()
        );
        assert!(
            !port.linked_devices().is_empty(),
            "the sensors keep their links: {:?}",
            port.linked_devices()
        );
        assert_eq!(
            port.state(),
            DeviceState::Ready,
            "the sensors keep the port ready"
        );
        let control = port.set_target(watt(180));
        assert!(
            control.is_err(),
            "with no trainer link a setpoint is refused, got {control:?}"
        );

        // The last link closes the port.
        for sensor in port.linked_devices() {
            port.disconnect_device(&sensor)
                .expect("disconnect the remaining links");
        }
        assert_eq!(
            port.state(),
            DeviceState::Closed,
            "no link left: the port is closed"
        );
        assert!(
            port.linked_devices().is_empty(),
            "a closed port holds no link: {:?}",
            port.linked_devices()
        );
    }
}
