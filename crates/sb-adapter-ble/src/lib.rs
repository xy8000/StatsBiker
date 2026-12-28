//! Direct BLE adapter (FTMS and the DEV-02 sensors), behind
//! `sb_ports::TrainerPort`.
//!
//! This is the **only** crate in the workspace that may name `btleplug` or any
//! platform radio API; `scripts/check-architecture.sh` fails the build if the
//! name appears anywhere else (PLT-18, NFR-56, ADR-0003).
//!
//! Two things make the mapping non-trivial and are the reason it lives here:
//!
//! * **Async is an adapter detail** (ADR-0005). `btleplug` is async; the port
//!   is synchronous. A worker thread owns a current-thread runtime, the port
//!   methods send a command and wait for the result, and no future escapes
//!   this file.
//! * **FTMS carries no timestamp** (§7.2). The adapter reports what it read;
//!   the use case stamps ride-relative time when it commits the batch.
//!
//! Sensors (heart rate `0x180D`, cycling power `0x1818`, cycling speed and
//! cadence `0x1816`, DEV-02) connect through the same port independently of
//! the trainer, are discovered read-only (`controllable == false`) and deliver
//! their readings through `poll_sample` under `SourceId(device, metric)`.
//!
//! Without the `ble` feature the crate carries no transport (`AVAILABLE` is
//! false) but the payload parsers are still compiled and tested: a build with
//! no radio is a build, not an error (PLT-12).

#![deny(unsafe_code)]

// BE-95 (D-APK-6, Q54 = a): the JNI entry `Ble.kt` calls from the phone's
// `MainActivity.onCreate` -> `btleplug::platform::init`. Android target in the
// `ble` build only; the crate denies unsafe code everywhere else (the one JNI
// symbol carries a scoped `allow(unsafe_code)`, like `sb-adapter-android`).
#[cfg(all(target_os = "android", feature = "ble"))]
pub mod android;

/// Whether this build carries a radio.
pub const AVAILABLE: bool = cfg!(feature = "ble");

/// The FTMS service and the three characteristics the product uses (DEV-01).
pub mod ftms {
    pub const SERVICE: &str = "00001826-0000-1000-8000-00805f9b34fb";
    pub const FEATURE: &str = "00002acc-0000-1000-8000-00805f9b34fb";
    pub const INDOOR_BIKE_DATA: &str = "00002ad2-0000-1000-8000-00805f9b34fb";
    pub const CONTROL_POINT: &str = "00002ad9-0000-1000-8000-00805f9b34fb";
    /// Supported Resistance Level Range (`0x2AD6`, FTMS 1.0.1 §4.13.4):
    /// minimum, maximum and increment as three little-endian UINT16 in 0.1
    /// units. Optional; read at connect when present.
    pub const SUPPORTED_RESISTANCE_RANGE: &str = "00002ad6-0000-1000-8000-00805f9b34fb";

    /// FTMS op codes the product uses.
    pub const OP_REQUEST_CONTROL: u8 = 0x00;
    /// Set Target Resistance Level (WKT-26, BE-22): the SIM gear write.
    pub const OP_SET_TARGET_RESISTANCE: u8 = 0x04;
    pub const OP_SET_TARGET_POWER: u8 = 0x05;
    pub const OP_STOP: u8 = 0x08;

    /// The two 32-bit bit fields of the Fitness Machine Feature
    /// characteristic (`0x2ACC`, FTMS 1.0.1 §4.3): Fitness Machine Features
    /// first, Target Setting Features second.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct Features {
        pub machine: u32,
        pub target: u32,
    }

    impl Features {
        /// Bit 1: Cadence Supported.
        pub const fn cadence(self) -> bool {
            self.machine & (1 << 1) != 0
        }

        /// Bit 7: Resistance Level Supported (measurement).
        pub const fn resistance_level(self) -> bool {
            self.machine & (1 << 7) != 0
        }

        /// Bit 10: Heart Rate Measurement Supported.
        pub const fn heart_rate(self) -> bool {
            self.machine & (1 << 10) != 0
        }

        /// Bit 14: Power Measurement Supported.
        pub const fn power_measurement(self) -> bool {
            self.machine & (1 << 14) != 0
        }

        /// Target Setting bit 2: Resistance Target Setting Supported.
        pub const fn resistance_target(self) -> bool {
            self.target & (1 << 2) != 0
        }

        /// Target Setting bit 3: Power Target Setting Supported (ERG).
        pub const fn power_target(self) -> bool {
            self.target & (1 << 3) != 0
        }

        /// Target Setting bit 13: Indoor Bike Simulation Parameters
        /// Supported (SIM).
        pub const fn simulation(self) -> bool {
            self.target & (1 << 13) != 0
        }
    }

    /// Decode the Fitness Machine Feature characteristic value. The
    /// characteristic is two little-endian 32-bit fields (8 octets); a shorter
    /// payload is rejected, never guessed.
    pub fn parse_feature(bytes: &[u8]) -> Option<Features> {
        if bytes.len() < 8 {
            return None;
        }
        Some(Features {
            machine: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            target: u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
        })
    }
}

/// Decode one Indoor Bike Data notification.
///
/// Returns `(cadence_rpm, power_w)`, either of which may be absent depending on
/// the flags. Field order is fixed by the FTMS specification: flags, then
/// instantaneous speed (present when bit 0 is **clear** — the inverted flag the
/// spec is known for), cadence (bit 2), total distance (bit 4, 24 bit),
/// resistance (bit 5), instantaneous power (bit 6).
pub fn parse_indoor_bike_data(bytes: &[u8]) -> Option<(Option<u8>, Option<u16>)> {
    if bytes.len() < 2 {
        return None;
    }
    let flags = u16::from_le_bytes([bytes[0], bytes[1]]);
    let mut offset = 2usize;
    let mut cadence = None;
    let mut power = None;

    if flags & 0x0001 == 0 {
        offset = offset.checked_add(2)?; // instantaneous speed
    }
    if flags & 0x0004 != 0 {
        let v = u16::from_le_bytes([*bytes.get(offset)?, *bytes.get(offset + 1)?]);
        cadence = Some(u8::try_from(v / 2).unwrap_or(u8::MAX)); // 0.5 rpm units
        offset += 2;
    }
    if flags & 0x0010 != 0 {
        offset += 3; // total distance, 24 bit
    }
    if flags & 0x0020 != 0 {
        offset += 2; // resistance level, sint16
    }
    if flags & 0x0040 != 0 {
        let v = i16::from_le_bytes([*bytes.get(offset)?, *bytes.get(offset + 1)?]);
        power = Some(v.max(0) as u16);
    }
    if offset > bytes.len() {
        return None;
    }
    Some((cadence, power))
}

/// Encode a Set Target Power request for the control point.
pub fn encode_target_power(watts: u16) -> [u8; 3] {
    let [lo, hi] = (watts as i16).to_le_bytes();
    [ftms::OP_SET_TARGET_POWER, lo, hi]
}

/// The trainer's Supported Resistance Level Range (`0x2AD6`): minimum,
/// maximum and increment, in FTMS units of 0.1 (FTMS 1.0.1 §4.13.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResistanceRange {
    /// The minimum level in 0.1 units.
    pub min: u16,
    /// The maximum level in 0.1 units.
    pub max: u16,
    /// The increment in 0.1 units.
    pub increment: u16,
}

impl ResistanceRange {
    /// The spec-conform fallback when the trainer does not expose `0x2AD6`:
    /// the UINT8 payload range `0..=255` (0.0 … 25.5, step 0.1).
    pub const fn spec_default() -> Self {
        Self {
            min: 0,
            max: 255,
            increment: 1,
        }
    }

    /// The UINT8 Target Resistance Level payload value for a gear step:
    /// gear 0 = minimum, gear 9 = maximum, linear in between, rounded
    /// half-up and clamped to the UINT8 parameter `0..=255`.
    pub fn level_for(&self, gear: sb_domain::GearLevel) -> u8 {
        let span = u32::from(self.max.saturating_sub(self.min));
        let offset = (span * u32::from(gear.value()) + 4) / 9;
        let level = u32::from(self.min) + offset;
        u8::try_from(level.min(255)).unwrap_or(u8::MAX)
    }
}

/// Decode Supported Resistance Level Range (`0x2AD6`): three little-endian
/// UINT16 (minimum, maximum, increment), six octets; shorter payloads and a
/// maximum below the minimum are rejected, never guessed.
pub fn parse_resistance_range(bytes: &[u8]) -> Option<ResistanceRange> {
    if bytes.len() < 6 {
        return None;
    }
    let min = u16::from_le_bytes([bytes[0], bytes[1]]);
    let max = u16::from_le_bytes([bytes[2], bytes[3]]);
    let increment = u16::from_le_bytes([bytes[4], bytes[5]]);
    if max < min {
        return None;
    }
    Some(ResistanceRange {
        min,
        max,
        increment,
    })
}

/// The FTMS Set Target Resistance Level write (opcode `0x04`): the SIM gear
/// write of a free ride (WKT-26, operator decision 2026-12-23).
///
/// FTMS 1.0.1 §4.16.2.5 / Table 4.15 defines the parameter as **one UINT8**
/// in unitless 0.1 resolution (max 25.5): `[0x04, level]`. `range` is the
/// trainer's `0x2AD6` range, or [`ResistanceRange::spec_default`] when the
/// trainer does not expose it.
pub fn encode_target_resistance_level(
    gear: sb_domain::GearLevel,
    range: Option<ResistanceRange>,
) -> [u8; 2] {
    let level = range
        .unwrap_or(ResistanceRange::spec_default())
        .level_for(gear);
    [ftms::OP_SET_TARGET_RESISTANCE, level]
}

/// The three BLE sensor services and their measurement payloads (DEV-02,
/// BE-13).
///
/// Heart rate (`0x180D` / `0x2A37`), cycling power (`0x1818` / `0x2A63`) and
/// cycling speed and cadence (`0x1816` / `0x2A5B`) are paired independently of
/// the trainer. The parsers and the CSC derivation live here rather than
/// behind the `ble` feature, so `cargo test --workspace` checks every payload
/// on a build with no radio.
pub mod sensor {
    /// Heart Rate service (`0x180D`) and its Measurement characteristic
    /// (`0x2A37`).
    pub const HEART_RATE_SERVICE: &str = "0000180d-0000-1000-8000-00805f9b34fb";
    pub const HEART_RATE_MEASUREMENT: &str = "00002a37-0000-1000-8000-00805f9b34fb";

    /// Cycling Power service (`0x1818`) and its Measurement characteristic
    /// (`0x2A63`).
    pub const CYCLING_POWER_SERVICE: &str = "00001818-0000-1000-8000-00805f9b34fb";
    pub const CYCLING_POWER_MEASUREMENT: &str = "00002a63-0000-1000-8000-00805f9b34fb";

    /// Cycling Speed and Cadence service (`0x1816`) and its Measurement
    /// characteristic (`0x2A5B`).
    pub const CSC_SERVICE: &str = "00001816-0000-1000-8000-00805f9b34fb";
    pub const CSC_MEASUREMENT: &str = "00002a5b-0000-1000-8000-00805f9b34fb";

    /// The standard-GATT sensor facts (HR-Tracker #236): Battery Service
    /// (`0x180F`) with Battery Level (`0x2A19`, read, uint8 0…=100) and the
    /// Heart Rate service's Body Sensor Location (`0x2A38`, read, one byte
    /// 0…=6). Optional on every model; a missing read is `None`, never a
    /// connect failure.
    pub const BATTERY_SERVICE: &str = "0000180f-0000-1000-8000-00805f9b34fb";
    pub const BATTERY_LEVEL: &str = "00002a19-0000-1000-8000-00805f9b34fb";
    pub const BODY_SENSOR_LOCATION: &str = "00002a38-0000-1000-8000-00805f9b34fb";

    /// Decode one Heart Rate Measurement (`0x2A37`) notification into bpm.
    ///
    /// Byte 0 is the flags byte; bit 0 selects the value format (0 = uint8,
    /// 1 = uint16 little endian), bit 1 is Sensor Contact detected and bit 2
    /// Sensor Contact supported. The optional energy-expended and RR-interval
    /// fields after the value are not needed for the reading. A truncated
    /// frame, a value above 255 bpm, `0 bpm` (a strap sends it when it has no
    /// reading) and a frame that says contact is supported but not detected
    /// are all rejected — no sample rather than a fake one (HR-Tracker #236).
    pub fn parse_heart_rate_measurement(bytes: &[u8]) -> Option<u8> {
        let flags = *bytes.first()?;
        let contact_supported = flags & 0x04 != 0;
        let contact_detected = flags & 0x02 != 0;
        if contact_supported && !contact_detected {
            return None;
        }
        let value = if flags & 0x01 == 0 {
            u16::from(*bytes.get(1)?)
        } else {
            u16::from_le_bytes([*bytes.get(1)?, *bytes.get(2)?])
        };
        let bpm = u8::try_from(value).ok()?;
        if bpm == 0 {
            return None;
        }
        Some(bpm)
    }

    /// Decode one Battery Level (`0x2A19`) read: one octet in percent. A
    /// value above 100 is not a percentage and is rejected, never clamped
    /// (HR-Tracker #236).
    pub fn parse_battery_level(bytes: &[u8]) -> Option<u8> {
        let level = *bytes.first()?;
        (level <= 100).then_some(level)
    }

    /// Decode one Body Sensor Location (`0x2A38`) read: the seven SIG values
    /// map to [`sb_ports::BodyLocation`]; any other byte is `None`.
    pub fn parse_body_sensor_location(bytes: &[u8]) -> Option<sb_ports::BodyLocation> {
        sb_ports::BodyLocation::from_byte(*bytes.first()?)
    }

    /// Decode the Instantaneous Power (W) of one Cycling Power Measurement
    /// (`0x2A63`) notification. The payload starts with flags (uint16 LE)
    /// followed by instantaneous power (sint16 LE); the optional fields after
    /// it depend on the flags and are not needed for the reading. Negative
    /// values clamp to 0, like the FTMS decoding.
    pub fn parse_cycling_power_measurement(bytes: &[u8]) -> Option<u16> {
        if bytes.len() < 4 {
            return None;
        }
        let power = i16::from_le_bytes([bytes[2], bytes[3]]);
        Some(power.max(0) as u16)
    }

    /// The cumulative counters of one Cycling Speed and Cadence Measurement
    /// (`0x2A5B`) notification.
    ///
    /// Flags (byte 0): bit 0 = wheel revolution data present (uint32
    /// revolutions, uint16 event time in 1/1024 s), bit 1 = crank revolution
    /// data present (uint16 revolutions, uint16 event time in 1/1024 s).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct CscMeasurement {
        wheel: Option<(u32, u16)>,
        crank: Option<(u16, u16)>,
    }

    impl CscMeasurement {
        /// Cumulative wheel revolutions and the wheel event time (1/1024 s).
        pub fn wheel_revolutions(&self) -> Option<(u32, u16)> {
            self.wheel
        }

        /// Cumulative crank revolutions and the crank event time (1/1024 s).
        pub fn crank_revolutions(&self) -> Option<(u16, u16)> {
            self.crank
        }
    }

    /// Decode one CSC Measurement (`0x2A5B`) notification. A frame that
    /// carries neither wheel nor crank data is rejected.
    pub fn parse_csc_measurement(bytes: &[u8]) -> Option<CscMeasurement> {
        let flags = *bytes.first()?;
        let mut offset = 1usize;
        let wheel = if flags & 0x01 != 0 {
            let revolutions = u32::from_le_bytes([
                *bytes.get(offset)?,
                *bytes.get(offset + 1)?,
                *bytes.get(offset + 2)?,
                *bytes.get(offset + 3)?,
            ]);
            let event_time = u16::from_le_bytes([*bytes.get(offset + 4)?, *bytes.get(offset + 5)?]);
            offset += 6;
            Some((revolutions, event_time))
        } else {
            None
        };
        let crank = if flags & 0x02 != 0 {
            let revolutions = u16::from_le_bytes([*bytes.get(offset)?, *bytes.get(offset + 1)?]);
            let event_time = u16::from_le_bytes([*bytes.get(offset + 2)?, *bytes.get(offset + 3)?]);
            Some((revolutions, event_time))
        } else {
            None
        };
        if wheel.is_none() && crank.is_none() {
            return None;
        }
        Some(CscMeasurement { wheel, crank })
    }

    /// The reading derived from one CSC measurement against the previous one.
    /// Either field is `None` when the payload carried no data for it or its
    /// event time did not advance.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct CscReading {
        pub cadence_rpm: Option<u8>,
        pub speed_kmh: Option<u16>,
    }

    /// Default wheel circumference for the speed derivation: 700 x 25 mm
    /// tyres, 2105 mm.
    pub const DEFAULT_WHEEL_CIRCUMFERENCE_MM: u16 = 2105;

    /// Derives speed (km/h) and cadence (rpm) from successive CSC
    /// measurements.
    ///
    /// The CSC payload carries cumulative revolution counts and the device's
    /// own event time in 1/1024 s, so no clock is read here (§7.2): the first
    /// measurement only seeds the counters and the second and later ones give
    /// a delta. Counter wrap-around is the wrapping difference; a repeated
    /// event time yields no reading.
    #[derive(Debug, Clone)]
    pub struct CscTracker {
        wheel_circumference_mm: u16,
        previous_wheel: Option<(u32, u16)>,
        previous_crank: Option<(u16, u16)>,
    }

    impl Default for CscTracker {
        fn default() -> Self {
            Self::new()
        }
    }

    impl CscTracker {
        pub fn new() -> Self {
            Self::with_wheel_circumference_mm(DEFAULT_WHEEL_CIRCUMFERENCE_MM)
        }

        pub fn with_wheel_circumference_mm(wheel_circumference_mm: u16) -> Self {
            Self {
                wheel_circumference_mm,
                previous_wheel: None,
                previous_crank: None,
            }
        }

        /// Feed one measurement; returns the reading derived against the
        /// previous one (all `None` on the first measurement).
        pub fn update(&mut self, measurement: &CscMeasurement) -> CscReading {
            let mut reading = CscReading::default();

            if let Some(wheel) = measurement.wheel {
                if let Some((prev_revs, prev_time)) = self.previous_wheel {
                    reading.speed_kmh =
                        speed_kmh(prev_revs, prev_time, wheel, self.wheel_circumference_mm);
                }
                self.previous_wheel = Some(wheel);
            }

            if let Some(crank) = measurement.crank {
                if let Some((prev_revs, prev_time)) = self.previous_crank {
                    reading.cadence_rpm = cadence_rpm(prev_revs, prev_time, crank);
                }
                self.previous_crank = Some(crank);
            }

            reading
        }
    }

    /// Whole km/h from a wheel delta: revolutions × circumference / event time.
    fn speed_kmh(
        previous_revs: u32,
        previous_time: u16,
        (revs, time): (u32, u16),
        circumference_mm: u16,
    ) -> Option<u16> {
        let delta_revs = revs.wrapping_sub(previous_revs);
        let delta_time = time.wrapping_sub(previous_time);
        if delta_time == 0 {
            return None;
        }
        // mm/s = revs * circumference_mm * 1024 / delta_time
        // km/h = mm/s * 3.6 / 1000 = mm/s * 9 / 2500
        let numerator = u128::from(delta_revs) * u128::from(circumference_mm) * 1024 * 9;
        let denominator = u128::from(delta_time) * 2500;
        let kmh = (numerator + denominator / 2) / denominator;
        Some(u16::try_from(kmh).unwrap_or(u16::MAX))
    }

    /// Whole rpm from a crank delta: revolutions × 60 / seconds.
    fn cadence_rpm(previous_revs: u16, previous_time: u16, (revs, time): (u16, u16)) -> Option<u8> {
        let delta_revs = revs.wrapping_sub(previous_revs);
        let delta_time = time.wrapping_sub(previous_time);
        if delta_time == 0 {
            return None;
        }
        let numerator = u32::from(delta_revs) * 60 * 1024;
        let denominator = u32::from(delta_time);
        let rpm = (numerator + denominator / 2) / denominator;
        Some(u8::try_from(rpm).unwrap_or(u8::MAX))
    }
}

/// What a peripheral is to this product, decided from the characteristics
/// service discovery returned (DEV-01 trainer, DEV-02 sensors).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeripheralRole {
    /// FTMS trainer: Control Point and Indoor Bike Data. The only role that
    /// accepts a setpoint.
    Trainer,
    /// Heart rate strap (`0x180D` / `0x2A37`).
    HeartRate,
    /// Cycling power meter (`0x1818` / `0x2A63`).
    CyclingPower,
    /// Cycling speed and cadence sensor (`0x1816` / `0x2A5B`).
    SpeedCadence,
}

impl PeripheralRole {
    /// Whether the device accepts control writes (FTMS Request Control, set
    /// target, release). Sensors never do (DEV-02); a trainer decides from its
    /// discovered capabilities (BE-14).
    pub fn controllable(self) -> bool {
        matches!(self, Self::Trainer)
    }

    /// Default capabilities of a complete device of this role (PLT-12).
    ///
    /// A trainer's real capabilities come from
    /// [`capabilities_from_characteristics`] (BE-14): the Feature value and
    /// the presence of Control Point decide them, not the role alone.
    pub fn capabilities(self) -> sb_ports::Capabilities {
        use sb_ports::Capabilities;
        match self {
            Self::Trainer => Capabilities {
                control: true,
                simulation: true,
                resistance: true,
                power: true,
                cadence: true,
                ..Capabilities::default()
            },
            Self::HeartRate => Capabilities {
                heart_rate: true,
                ..Capabilities::default()
            },
            Self::CyclingPower => Capabilities {
                power: true,
                ..Capabilities::default()
            },
            Self::SpeedCadence => Capabilities {
                cadence: true,
                speed: true,
                ..Capabilities::default()
            },
        }
    }
    /// The discovery vocabulary kind of this role (BE-46, A-BLE-3): the scan
    /// list labels every peripheral from it.
    pub fn kind(self) -> sb_ports::DeviceKind {
        use sb_ports::DeviceKind;
        match self {
            Self::Trainer => DeviceKind::Trainer,
            Self::HeartRate => DeviceKind::HeartRate,
            Self::CyclingPower => DeviceKind::CyclingPower,
            Self::SpeedCadence => DeviceKind::SpeedCadence,
        }
    }
}

/// Decide what a peripheral is from the characteristic UUIDs its service
/// discovery returned.
///
/// A peripheral carrying any FTMS characteristic is a trainer; the
/// capabilities themselves (a missing Control Point makes it read-only) are
/// [`capabilities_from_characteristics`]' business (DEV-01, BE-14):
/// otherwise the first of heart rate, cycling power and CSC decides (DEV-02).
/// A peripheral that advertises none of them is `Unsupported`.
pub fn role_from_characteristics(uuids: &[String]) -> Result<PeripheralRole, sb_ports::PortError> {
    let has = |uuid: &str| uuids.iter().any(|found| found == uuid);
    if has(ftms::FEATURE) || has(ftms::INDOOR_BIKE_DATA) || has(ftms::CONTROL_POINT) {
        return Ok(PeripheralRole::Trainer);
    }
    if has(sensor::HEART_RATE_MEASUREMENT) {
        return Ok(PeripheralRole::HeartRate);
    }
    if has(sensor::CYCLING_POWER_MEASUREMENT) {
        return Ok(PeripheralRole::CyclingPower);
    }
    if has(sensor::CSC_MEASUREMENT) {
        return Ok(PeripheralRole::SpeedCadence);
    }
    Err(sb_ports::PortError::Unsupported("no supported service"))
}

/// Decide what a peripheral is from the service UUIDs a scan advertises
/// (BE-46): each known service maps to the characteristic that identifies its
/// role, and the same [`role_from_characteristics`] rule decides. A peripheral
/// advertising none of the known services is `None` and is left out of the scan
/// list — unknown services are refused, never guessed.
pub fn role_from_services(services: &[String]) -> Option<PeripheralRole> {
    let mut uuids = Vec::new();
    for service in services {
        let characteristic = match service.as_str() {
            ftms::SERVICE => ftms::INDOOR_BIKE_DATA,
            sensor::HEART_RATE_SERVICE => sensor::HEART_RATE_MEASUREMENT,
            sensor::CYCLING_POWER_SERVICE => sensor::CYCLING_POWER_MEASUREMENT,
            sensor::CSC_SERVICE => sensor::CSC_MEASUREMENT,
            _ => continue,
        };
        uuids.push(characteristic.to_string());
    }
    role_from_characteristics(&uuids).ok()
}

/// Clamp a radio's `i16` RSSI reading into the port's `i8` range (BE-46,
/// A-BLE-3): the platform reports dBm as `i16`, the contract carries `i8`.
/// Out-of-range readings clamp to the bounds; `None` stays `None`.
pub fn clamp_rssi(rssi: Option<i16>) -> Option<i8> {
    rssi.map(|dbm| dbm.clamp(i16::from(i8::MIN), i16::from(i8::MAX)) as i8)
}

/// The FTMS capabilities decided from the characteristics service discovery
/// returned and the Feature value read after connect (DEV-01, BE-14).
///
/// - A trainer advertising FTMS without Control Point is labelled read-only:
///   `control == false`, `missing` names `ControlPoint`, and recording stays
///   allowed (`power`/`cadence` come from the Feature bits).
/// - Feature bits report what the target setting supports: power target (ERG),
///   resistance target, indoor bike simulation (SIM); an absent bit disables
///   that capability and is named in `missing`.
/// - A sensor reports its own metrics as read-only, with nothing missing.
pub fn capabilities_from_characteristics(
    uuids: &[String],
    feature: Option<ftms::Features>,
) -> sb_ports::Capabilities {
    use sb_ports::{Capabilities, MissingCharacteristics};
    let has = |uuid: &str| uuids.iter().any(|found| found == uuid);
    let is_trainer = has(ftms::FEATURE) || has(ftms::INDOOR_BIKE_DATA) || has(ftms::CONTROL_POINT);
    if !is_trainer {
        return match role_from_characteristics(uuids) {
            Ok(role) => role.capabilities(),
            Err(_) => Capabilities::default(),
        };
    }

    let has_control_point = has(ftms::CONTROL_POINT);
    let has_indoor_bike_data = has(ftms::INDOOR_BIKE_DATA);
    let mut missing = if has_control_point {
        MissingCharacteristics::NONE
    } else {
        MissingCharacteristics::CONTROL_POINT
    };
    if !has_indoor_bike_data {
        missing = missing.with(MissingCharacteristics::INDOOR_BIKE_DATA);
    }

    let Some(features) = feature else {
        // The Feature characteristic is absent or unreadable: the capability
        // is stated as unknown, not assumed (PLT-12).
        return Capabilities {
            missing: missing.with(MissingCharacteristics::FEATURE),
            ..Capabilities::default()
        };
    };

    if !features.power_target() {
        missing = missing.with(MissingCharacteristics::TARGET_POWER);
    }
    if !features.resistance_target() {
        missing = missing.with(MissingCharacteristics::TARGET_RESISTANCE);
    }
    if !features.simulation() {
        missing = missing.with(MissingCharacteristics::SIMULATION);
    }

    Capabilities {
        control: has_control_point && features.power_target(),
        simulation: has_control_point && features.simulation(),
        resistance: has_control_point
            && features.resistance_target()
            && features.resistance_level(),
        power: features.power_measurement(),
        cadence: features.cadence(),
        heart_rate: features.heart_rate(),
        speed: false,
        missing,
        sensor: sb_ports::SensorFacts::default(),
    }
}

#[cfg(feature = "ble")]
mod ble;

/// The adapter-private radio seam (BE-45): the production `btleplug` radio and,
/// under the test-only `fake-radio` feature, the in-memory scripted fake.
#[cfg(feature = "ble")]
mod radio;

#[cfg(feature = "ble")]
pub use ble::BleTrainer;

mod probe;

pub use probe::BleProbe;

/// Test-visible radio seam types only (`fake-radio` on top of `ble`); the
/// shell wires `BleTrainer::new` and never names one of these.
#[cfg(feature = "fake-radio")]
pub use radio::{
    FakeBehavior, FakeCharacteristicScript, FakePeripheralScript, FakeRadio, FakeRadioHandle,
    FakeWrite, Radio, RadioEvent, RadioPeripheral,
};

/// Classify an OS/stack error text as Bluetooth contention (#286): a short
/// classification word, never the raw error string. `None` means the error
/// says nothing about another program holding the adapter or the device.
///
/// The classification is a *suspicion* — the message above the adapter says
/// another program **may** be using it. It covers the refusals a held adapter
/// or device reports across BlueZ/DBus, WinRT and CoreBluetooth.
pub fn classify_contention(error_text: &str) -> Option<&'static str> {
    // DEV-14 (F4): a controller out of connection slots is no contention with
    // another program — the limit is the adapter's own. The one table below
    // decides what a slot refusal is, so the two classifiers cannot disagree.
    if classify_failure(error_text) == sb_domain::DeviceFailure::OutOfSlots {
        return None;
    }
    let text = error_text.to_ascii_lowercase();
    let has = |needle: &str| text.contains(needle);
    if has("permission denied")
        || has("permission")
        || has("not permitted")
        || has("not authorized")
        || has("access denied")
        || has("insufficient authentication")
    {
        return Some("access denied");
    }
    if has("operation already in progress") || has("already in progress") || has("inprogress") {
        return Some("adapter busy");
    }
    if has("authentication") && (has("fail") || has("timed out") || has("cancel")) {
        return Some("authentication failed");
    }
    if has("already connected") || has("connection already exists") {
        return Some("device busy");
    }
    if has("resource busy") || has("device or resource busy") || has("ebusy") || has("busy") {
        return Some("adapter busy");
    }
    None
}

/// Classify an OS/stack error text into the named failure vocabulary
/// (DEV-01, PLT-19, F3): what the athlete is told instead of the raw error
/// string. Every failure answers one word of [`sb_domain::DeviceFailure`];
/// the order of the table matters — a full adapter (out of slots) is checked
/// before the generic busy words, so a limit refusal is never worded as
/// another program's fault (F4).
pub fn classify_failure(error_text: &str) -> sb_domain::DeviceFailure {
    use sb_domain::DeviceFailure;
    const NEEDLES: [(&str, DeviceFailure); 46] = [
        ("permission", DeviceFailure::PermissionDenied),
        ("not permitted", DeviceFailure::PermissionDenied),
        ("notpermitted", DeviceFailure::PermissionDenied),
        ("not authorized", DeviceFailure::PermissionDenied),
        ("notauthorized", DeviceFailure::PermissionDenied),
        ("access denied", DeviceFailure::PermissionDenied),
        (
            "insufficient authentication",
            DeviceFailure::PermissionDenied,
        ),
        ("connection slot", DeviceFailure::OutOfSlots),
        ("no slot", DeviceFailure::OutOfSlots),
        ("out of slots", DeviceFailure::OutOfSlots),
        ("connection limit", DeviceFailure::OutOfSlots),
        ("too many connections", DeviceFailure::OutOfSlots),
        ("too many open files", DeviceFailure::OutOfSlots),
        ("max connections", DeviceFailure::OutOfSlots),
        ("maximum number of connections", DeviceFailure::OutOfSlots),
        ("no free connection", DeviceFailure::OutOfSlots),
        ("cannot hold another", DeviceFailure::OutOfSlots),
        // DEV-14 (F4): a controller that is out of resources refuses another
        // link in its own words — HCI "Connection Rejected due to Limited
        // Resources" (0x0d), HCI "Memory Capacity Exceeded" (0x07), the
        // BlueZ management status "No Resources" (0x07) and the kernel's
        // socket-buffer exhaustion. None of them is another program's fault.
        ("limited resources", DeviceFailure::OutOfSlots),
        ("insufficient resources", DeviceFailure::OutOfSlots),
        ("no resources", DeviceFailure::OutOfSlots),
        ("memory capacity exceeded", DeviceFailure::OutOfSlots),
        ("no buffer space", DeviceFailure::OutOfSlots),
        ("enospc", DeviceFailure::OutOfSlots),
        ("no bluetooth adapter", DeviceFailure::NoAdapter),
        ("no adapter", DeviceFailure::NoAdapter),
        ("adapter not available", DeviceFailure::NoAdapter),
        ("noadapter", DeviceFailure::NoAdapter),
        ("notavailable", DeviceFailure::NoAdapter),
        ("not found", DeviceFailure::NotFound),
        ("does not exist", DeviceFailure::NotFound),
        ("unknown object", DeviceFailure::NotFound),
        ("unknownobject", DeviceFailure::NotFound),
        ("no such device", DeviceFailure::NotFound),
        ("unknown device", DeviceFailure::NotFound),
        ("no such object", DeviceFailure::NotFound),
        ("timed out", DeviceFailure::Timeout),
        ("timeout", DeviceFailure::Timeout),
        ("etimedout", DeviceFailure::Timeout),
        ("deadline", DeviceFailure::Timeout),
        ("not supported", DeviceFailure::Unsupported),
        ("unsupported", DeviceFailure::Unsupported),
        ("not implemented", DeviceFailure::Unsupported),
        ("rejected", DeviceFailure::DeviceRejected),
        ("refused by the device", DeviceFailure::DeviceRejected),
        ("device refused", DeviceFailure::DeviceRejected),
        ("busy", DeviceFailure::BusyOtherProgram),
    ];
    let text = error_text.to_ascii_lowercase();
    let contended = [
        "operation already in progress",
        "already in progress",
        "inprogress",
        "already connected",
        "connection already exists",
        "resource busy",
        "ebusy",
        "authenticationfail",
        "authenticationcancel",
        "authentication timeout",
    ];
    let found = NEEDLES
        .iter()
        .find(|(needle, _)| text.contains(needle))
        .map(|(_, reason)| *reason);
    match found {
        Some(reason) => reason,
        None if contended.iter().any(|needle| text.contains(needle)) => {
            DeviceFailure::BusyOtherProgram
        }
        None => DeviceFailure::Unknown,
    }
}

/// A build with no radio. It implements the same port and says so on every
/// call, so a desktop build without Bluetooth is a labelled capability rather
/// than a panic (PLT-12), and the shell wires it without a conditional graph.
pub struct NoRadio;

impl sb_ports::HostCapabilitiesPort for NoRadio {
    fn host_capabilities(&self) -> sb_ports::HostCapabilities {
        sb_ports::HostCapabilities {
            ble: false,
            ant: false,
            background_recording: false,
            notifications: false,
            local_network: sb_ports::LocalNetworkAccess::NotAsked,
        }
    }
}

impl sb_ports::TrainerPort for NoRadio {
    fn scan(
        &mut self,
        _wait: std::time::Duration,
    ) -> Result<Vec<sb_ports::DiscoveredTrainer>, sb_ports::PortError> {
        Err(sb_ports::PortError::Unavailable(
            "this build has no BLE adapter",
        ))
    }

    fn connect(
        &mut self,
        _id: &sb_domain::DeviceId,
    ) -> Result<sb_ports::Capabilities, sb_ports::PortError> {
        Err(sb_ports::PortError::Unavailable(
            "this build has no BLE adapter",
        ))
    }

    fn request_control(&mut self) -> Result<(), sb_ports::PortError> {
        Err(sb_ports::PortError::Unavailable(
            "this build has no BLE adapter",
        ))
    }

    fn set_target(
        &mut self,
        _target: sb_domain::Watt,
    ) -> Result<sb_ports::Ack, sb_ports::PortError> {
        Err(sb_ports::PortError::Unavailable(
            "this build has no BLE adapter",
        ))
    }

    fn release(&mut self) -> Result<(), sb_ports::PortError> {
        Err(sb_ports::PortError::Unavailable(
            "this build has no BLE adapter",
        ))
    }

    fn set_gear(
        &mut self,
        _gear: sb_domain::GearLevel,
    ) -> Result<sb_ports::Ack, sb_ports::PortError> {
        Err(sb_ports::PortError::Unavailable(
            "this build has no BLE adapter",
        ))
    }

    fn state(&self) -> sb_domain::DeviceState {
        sb_domain::DeviceState::Closed
    }

    fn poll_sample(
        &mut self,
        _wait: std::time::Duration,
    ) -> Result<Option<sb_ports::SampleTick>, sb_ports::PortError> {
        Ok(None)
    }

    fn disconnect(&mut self) -> Result<(), sb_ports::PortError> {
        Ok(())
    }

    fn disconnect_device(
        &mut self,
        _device: &sb_domain::DeviceId,
    ) -> Result<(), sb_ports::PortError> {
        Ok(())
    }

    fn linked_devices(&mut self) -> Vec<sb_domain::DeviceId> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_power_is_little_endian_op_0x05() {
        assert_eq!(encode_target_power(200), [0x05, 0xC8, 0x00]);
        assert_eq!(encode_target_power(40), [0x05, 0x28, 0x00]);
    }

    #[test]
    fn target_resistance_level_is_op_0x04_plus_one_uint8() {
        let subject =
            |value| encode_target_resistance_level(sb_domain::GearLevel::new(value).unwrap(), None);
        // Spec-conform UINT8, 0.1 units, 0..=255: gear 0 = 0, gear 9 = 255.
        assert_eq!(subject(0), [0x04, 0x00]);
        assert_eq!(subject(3), [0x04, 85]);
        assert_eq!(subject(9), [0x04, 255]);
        // 12.5 => 0x7D is the FTMS 1.0.1 Table 4.15 vector.
        let half = encode_target_resistance_level(
            sb_domain::GearLevel::new(0).unwrap(),
            Some(ResistanceRange {
                min: 125,
                max: 125,
                increment: 1,
            }),
        );
        assert_eq!(half, [0x04, 0x7D]);
    }

    #[test]
    fn the_resistance_range_maps_gears_linearly_onto_the_uint8_parameter() {
        let range = ResistanceRange {
            min: 0,
            max: 100, // 10.0
            increment: 1,
        };
        let subject = |value| {
            encode_target_resistance_level(sb_domain::GearLevel::new(value).unwrap(), Some(range))
        };
        assert_eq!(subject(0), [0x04, 0]);
        assert_eq!(subject(9), [0x04, 100]);
        // 6 => 100·6/9 = 66.7 → 67
        assert_eq!(subject(6), [0x04, 67]);
        let high = ResistanceRange {
            min: 100,
            max: 400,
            increment: 1,
        };
        assert_eq!(high.level_for(sb_domain::GearLevel::new(0).unwrap()), 100);
        // Clamped to the UINT8 parameter.
        assert_eq!(high.level_for(sb_domain::GearLevel::new(9).unwrap()), 255);
    }

    #[test]
    fn supported_resistance_range_parses_three_little_endian_uint16() {
        let bytes = [0x00, 0x00, 0x64, 0x00, 0x01, 0x00];
        assert_eq!(
            parse_resistance_range(&bytes),
            Some(ResistanceRange {
                min: 0,
                max: 100,
                increment: 1,
            })
        );
        assert_eq!(parse_resistance_range(&bytes[..5]), None);
        // max below min is corrupt, not a range.
        assert_eq!(
            parse_resistance_range(&[0xFF, 0x00, 0x00, 0x00, 0x01, 0x00]),
            None
        );
    }

    #[test]
    fn indoor_bike_data_decodes_power_and_cadence() {
        // flags: cadence (0x04) + power (0x40), no instantaneous speed (bit 0 clear).
        let flags: u16 = 0x0044;
        let mut bytes = flags.to_le_bytes().to_vec();
        bytes.extend_from_slice(&2u16.to_le_bytes()); // speed present because bit 0 clear
        bytes.extend_from_slice(&180u16.to_le_bytes()); // 90 rpm
        bytes.extend_from_slice(&200i16.to_le_bytes());
        assert_eq!(parse_indoor_bike_data(&bytes), Some((Some(90), Some(200))));
    }

    #[test]
    fn a_truncated_notification_is_rejected_not_guessed() {
        assert_eq!(parse_indoor_bike_data(&[0x44, 0x00, 0x00]), None);
        assert_eq!(parse_indoor_bike_data(&[]), None);
    }

    #[test]
    fn heart_rate_measurement_decodes_both_value_formats() {
        // Flags 0x00: 8-bit value, no optional fields.
        assert_eq!(
            sensor::parse_heart_rate_measurement(&[0x00, 142]),
            Some(142)
        );
        // Sensor contact (bits 1-2) and energy expended (bit 3) do not move
        // the value; the energy field follows it.
        assert_eq!(
            sensor::parse_heart_rate_measurement(&[0x0E, 150, 0x10, 0x00]),
            Some(150)
        );
        // Flags bit 0 set: 16-bit little-endian value.
        assert_eq!(
            sensor::parse_heart_rate_measurement(&[0x01, 0x96, 0x00]),
            Some(150)
        );
        // RR intervals (bit 4) follow the value and are not needed.
        assert_eq!(
            sensor::parse_heart_rate_measurement(&[0x10, 88, 0x00, 0x01]),
            Some(88)
        );
    }

    #[test]
    fn heart_rate_contact_flags_and_zero_bpm_are_rejected_not_passed_on() {
        // 0 bpm is what a strap sends to say "no reading" (HR-Tracker #236).
        assert_eq!(sensor::parse_heart_rate_measurement(&[0x00, 0x00]), None);
        assert_eq!(
            sensor::parse_heart_rate_measurement(&[0x01, 0x00, 0x00]),
            None,
            "the 16-bit zero is rejected too"
        );
        // Sensor contact supported (bit 2) and detected (bit 1): a sample.
        assert_eq!(
            sensor::parse_heart_rate_measurement(&[0x06, 142]),
            Some(142)
        );
        // Contact supported but not detected: the strap is not measuring.
        assert_eq!(sensor::parse_heart_rate_measurement(&[0x04, 142]), None);
        // Contact not supported (bit 2 clear): the value stands as before.
        assert_eq!(
            sensor::parse_heart_rate_measurement(&[0x02, 142]),
            Some(142)
        );
    }

    #[test]
    fn battery_level_is_a_percentage_and_out_of_range_is_rejected() {
        assert_eq!(sensor::parse_battery_level(&[0]), Some(0));
        assert_eq!(sensor::parse_battery_level(&[85]), Some(85));
        assert_eq!(sensor::parse_battery_level(&[100]), Some(100));
        assert_eq!(
            sensor::parse_battery_level(&[101]),
            None,
            ">100 is not a percentage"
        );
        assert_eq!(sensor::parse_battery_level(&[0xFF]), None);
        assert_eq!(sensor::parse_battery_level(&[]), None);
    }

    #[test]
    fn body_sensor_location_maps_the_seven_sig_bytes_and_rejects_the_rest() {
        use sb_ports::BodyLocation;
        let cases = [
            (0u8, BodyLocation::Other),
            (1, BodyLocation::Chest),
            (2, BodyLocation::Wrist),
            (3, BodyLocation::Finger),
            (4, BodyLocation::Hand),
            (5, BodyLocation::EarLobe),
            (6, BodyLocation::Foot),
        ];
        for (byte, place) in cases {
            assert_eq!(sensor::parse_body_sensor_location(&[byte]), Some(place));
        }
        assert_eq!(sensor::parse_body_sensor_location(&[7]), None);
        assert_eq!(sensor::parse_body_sensor_location(&[0xFF]), None);
        assert_eq!(sensor::parse_body_sensor_location(&[]), None);
    }

    #[test]
    fn heart_rate_measurements_that_are_truncated_or_out_of_range_are_rejected() {
        assert_eq!(sensor::parse_heart_rate_measurement(&[]), None);
        assert_eq!(sensor::parse_heart_rate_measurement(&[0x00]), None);
        assert_eq!(
            sensor::parse_heart_rate_measurement(&[0x01, 0x96]),
            None,
            "the 16-bit value needs two bytes"
        );
        // 300 bpm does not fit the reading type: rejected, not clamped.
        assert_eq!(
            sensor::parse_heart_rate_measurement(&[0x01, 0x2C, 0x01]),
            None
        );
    }

    #[test]
    fn cycling_power_measurement_decodes_instantaneous_power() {
        // Flags 0x0000, instantaneous power 250 W.
        assert_eq!(
            sensor::parse_cycling_power_measurement(&[0x00, 0x00, 0xFA, 0x00]),
            Some(250)
        );
        // Optional fields follow the power field: pedal balance (bit 0) is
        // present and power is a negative sint16, which clamps to 0.
        let mut bytes = 0x0011u16.to_le_bytes().to_vec();
        bytes.extend_from_slice(&(-5i16).to_le_bytes());
        bytes.extend_from_slice(&[0x34, 0x12]);
        assert_eq!(sensor::parse_cycling_power_measurement(&bytes), Some(0));
        // Truncated: no power field.
        assert_eq!(sensor::parse_cycling_power_measurement(&[0x00, 0x00]), None);
        assert_eq!(sensor::parse_cycling_power_measurement(&[]), None);
    }

    fn csc_wheel(revs: u32, time: u16) -> Vec<u8> {
        let mut bytes = vec![0x01];
        bytes.extend_from_slice(&revs.to_le_bytes());
        bytes.extend_from_slice(&time.to_le_bytes());
        bytes
    }

    fn csc_both(wheel: (u32, u16), crank: (u16, u16)) -> Vec<u8> {
        let mut bytes = vec![0x03];
        bytes.extend_from_slice(&wheel.0.to_le_bytes());
        bytes.extend_from_slice(&wheel.1.to_le_bytes());
        bytes.extend_from_slice(&crank.0.to_le_bytes());
        bytes.extend_from_slice(&crank.1.to_le_bytes());
        bytes
    }

    #[test]
    fn csc_measurement_decodes_wheel_and_crank_counters() {
        let both = sensor::parse_csc_measurement(&csc_both((1234, 2048), (7, 1024))).unwrap();
        assert_eq!(both.wheel_revolutions(), Some((1234, 2048)));
        assert_eq!(both.crank_revolutions(), Some((7, 1024)));

        let wheel_only = sensor::parse_csc_measurement(&csc_wheel(10, 512)).unwrap();
        assert_eq!(wheel_only.wheel_revolutions(), Some((10, 512)));
        assert_eq!(wheel_only.crank_revolutions(), None);

        let mut crank_only = vec![0x02];
        crank_only.extend_from_slice(&3u16.to_le_bytes());
        crank_only.extend_from_slice(&1024u16.to_le_bytes());
        let crank_only = sensor::parse_csc_measurement(&crank_only).unwrap();
        assert_eq!(crank_only.wheel_revolutions(), None);
        assert_eq!(crank_only.crank_revolutions(), Some((3, 1024)));
    }

    #[test]
    fn csc_measurements_with_a_missing_or_truncated_field_are_rejected() {
        assert_eq!(
            sensor::parse_csc_measurement(&[0x00]),
            None,
            "no wheel and no crank data"
        );
        assert_eq!(sensor::parse_csc_measurement(&[]), None);
        assert_eq!(
            sensor::parse_csc_measurement(&[0x01, 0x0A, 0x00, 0x00, 0x00, 0x00]),
            None,
            "the wheel event time is truncated"
        );
        assert_eq!(
            sensor::parse_csc_measurement(&[0x02, 0x03, 0x00, 0x00]),
            None,
            "the crank event time is truncated"
        );
    }

    #[test]
    fn the_csc_tracker_derives_speed_and_cadence_from_two_measurements() {
        let mut tracker = sensor::CscTracker::new();
        let first = sensor::parse_csc_measurement(&csc_both((100, 1024), (5, 1024))).unwrap();
        assert_eq!(
            tracker.update(&first),
            sensor::CscReading::default(),
            "the first measurement only seeds the counters"
        );

        // 10 wheel revolutions in 2 s (2048 ticks) at 2105 mm: 37.9 km/h -> 38.
        // 3 crank revolutions in the same 2 s: 90 rpm.
        let second = sensor::parse_csc_measurement(&csc_both((110, 3072), (8, 3072))).unwrap();
        assert_eq!(
            tracker.update(&second),
            sensor::CscReading {
                cadence_rpm: Some(90),
                speed_kmh: Some(38),
            }
        );
    }

    #[test]
    fn the_csc_tracker_uses_the_configured_wheel_circumference() {
        let mut tracker = sensor::CscTracker::with_wheel_circumference_mm(2000);
        let first = sensor::parse_csc_measurement(&csc_wheel(0, 0)).unwrap();
        tracker.update(&first);
        // 10 revolutions in 2 s at 2000 mm: 10 m/s = 36 km/h.
        let second = sensor::parse_csc_measurement(&csc_wheel(10, 2048)).unwrap();
        assert_eq!(
            tracker.update(&second),
            sensor::CscReading {
                cadence_rpm: None,
                speed_kmh: Some(36),
            }
        );
    }

    #[test]
    fn the_csc_tracker_handles_counter_wrap_around_and_repeated_event_times() {
        let mut tracker = sensor::CscTracker::new();
        let first =
            sensor::parse_csc_measurement(&csc_both((u32::MAX - 1, 65000), (u16::MAX - 1, 65000)))
                .unwrap();
        tracker.update(&first);

        // Across the wraps: 4 wheel revolutions (u32), 2 crank revolutions
        // (u16) and 1024 ticks = 1 s in event time (u16).
        let second = sensor::parse_csc_measurement(&csc_both((2, 488), (0, 488))).unwrap();
        let reading = tracker.update(&second);
        assert_eq!(reading.cadence_rpm, Some(120), "2 revs in 1 s");
        assert_eq!(
            reading.speed_kmh,
            Some(30),
            "4 revs x 2.105 m in 1 s = 8.42 m/s = 30.3 km/h"
        );

        // The same event time again is not a time delta: no reading.
        let repeat = sensor::parse_csc_measurement(&csc_both((3, 488), (0, 488))).unwrap();
        assert_eq!(tracker.update(&repeat), sensor::CscReading::default());
    }

    fn uuids(list: &[&str]) -> Vec<String> {
        list.iter().map(|uuid| uuid.to_string()).collect()
    }

    fn feature_bytes(machine: u32, target: u32) -> Vec<u8> {
        let mut bytes = machine.to_le_bytes().to_vec();
        bytes.extend_from_slice(&target.to_le_bytes());
        bytes
    }

    #[test]
    fn the_ftms_feature_payload_decodes_machine_and_target_bits() {
        // Machine: cadence (bit 1), resistance level (bit 7), heart rate (bit
        // 10), power measurement (bit 14) = 0x0000_4482. Target: resistance
        // target (bit 2), power target (bit 3), indoor bike simulation (bit
        // 13) = 0x0000_200C.
        let payload = feature_bytes(0x0000_4482, 0x0000_200C);
        assert_eq!(
            payload,
            vec![0x82, 0x44, 0x00, 0x00, 0x0C, 0x20, 0x00, 0x00],
            "little-endian FTMS Feature payload"
        );
        let features = ftms::parse_feature(&payload).unwrap();
        assert_eq!(
            features,
            ftms::Features {
                machine: 0x0000_4482,
                target: 0x0000_200C,
            }
        );
        assert!(features.cadence());
        assert!(features.resistance_level());
        assert!(features.heart_rate());
        assert!(features.power_measurement());
        assert!(features.resistance_target());
        assert!(features.power_target());
        assert!(features.simulation());

        let empty = ftms::parse_feature(&feature_bytes(0, 0)).unwrap();
        assert!(!empty.cadence());
        assert!(!empty.resistance_level());
        assert!(!empty.heart_rate());
        assert!(!empty.power_measurement());
        assert!(!empty.resistance_target());
        assert!(!empty.power_target());
        assert!(!empty.simulation());
    }

    #[test]
    fn a_truncated_feature_payload_is_rejected_not_guessed() {
        assert_eq!(ftms::parse_feature(&[]), None);
        assert_eq!(ftms::parse_feature(&[0x82, 0x44, 0x00, 0x00]), None);
        let mut short = feature_bytes(0x4482, 0x200C);
        short.truncate(7);
        assert_eq!(ftms::parse_feature(&short), None);
    }

    #[test]
    fn a_trainer_without_control_point_is_labelled_read_only_with_the_reason() {
        let uuids = uuids(&[ftms::FEATURE, ftms::INDOOR_BIKE_DATA]);
        assert_eq!(
            role_from_characteristics(&uuids),
            Ok(PeripheralRole::Trainer),
            "FTMS without Control Point is still a trainer, not a refusal"
        );
        let features = ftms::parse_feature(&feature_bytes(0x0000_4482, 0x0000_200C));
        let capabilities = capabilities_from_characteristics(&uuids, features);
        assert!(!capabilities.control, "DEV-01: control = false");
        assert!(
            capabilities
                .missing
                .contains(sb_ports::MissingCharacteristics::CONTROL_POINT),
            "the missing Control Point is named"
        );
        assert_eq!(
            capabilities.read_only_reason(),
            Some(sb_ports::MissingCharacteristic::ControlPoint.reason())
        );
        assert!(!capabilities.simulation);
        assert!(!capabilities.resistance);
        assert!(
            capabilities.power && capabilities.cadence,
            "recording stays allowed: Feature still reports power and cadence"
        );
    }

    #[test]
    fn the_feature_bits_report_missing_capabilities_before_the_ride() {
        let uuids = uuids(&[ftms::FEATURE, ftms::INDOOR_BIKE_DATA, ftms::CONTROL_POINT]);
        // Power target only: no resistance target, no simulation.
        let features = ftms::parse_feature(&feature_bytes(1 << 14, 1 << 3));
        let capabilities = capabilities_from_characteristics(&uuids, features);
        assert!(capabilities.control, "Control Point + Power Target = ERG");
        assert!(capabilities.power);
        assert!(!capabilities.cadence);
        assert!(!capabilities.resistance);
        assert!(!capabilities.simulation);
        assert!(
            capabilities
                .missing
                .contains(sb_ports::MissingCharacteristics::TARGET_RESISTANCE)
        );
        assert!(
            capabilities
                .missing
                .contains(sb_ports::MissingCharacteristics::SIMULATION)
        );
        assert!(
            !capabilities
                .missing
                .contains(sb_ports::MissingCharacteristics::CONTROL_POINT)
        );
        let words: Vec<&str> = capabilities
            .missing
            .items()
            .map(|item| item.word())
            .collect();
        assert_eq!(words, vec!["targetResistance", "simulation"]);
    }

    #[test]
    fn an_unreadable_feature_leaves_capabilities_unstated_and_names_it() {
        let uuids = uuids(&[ftms::FEATURE, ftms::INDOOR_BIKE_DATA, ftms::CONTROL_POINT]);
        let capabilities = capabilities_from_characteristics(&uuids, None);
        assert!(!capabilities.control, "PLT-12: no assumed capability");
        assert!(!capabilities.power);
        assert!(!capabilities.cadence);
        assert!(
            capabilities
                .missing
                .contains(sb_ports::MissingCharacteristics::FEATURE)
        );
        assert_eq!(
            capabilities.read_only_reason(),
            Some(sb_ports::MissingCharacteristic::Feature.reason())
        );
    }

    #[test]
    fn a_peripheral_with_both_ftms_characteristics_is_a_controllable_trainer() {
        let uuids = uuids(&[
            ftms::FEATURE,
            ftms::INDOOR_BIKE_DATA,
            ftms::CONTROL_POINT,
            // A trainer that also exposes a cycling power service stays the
            // control role (DEV-01, DEV-04).
            sensor::CYCLING_POWER_MEASUREMENT,
        ]);
        let role = role_from_characteristics(&uuids).unwrap();
        assert_eq!(role, PeripheralRole::Trainer);
        assert!(role.controllable());
        let features = ftms::parse_feature(&feature_bytes(0x0000_4482, 0x0000_200C));
        let capabilities = capabilities_from_characteristics(&uuids, features);
        assert!(capabilities.control);
        assert!(capabilities.simulation);
        assert!(capabilities.resistance);
        assert!(capabilities.power);
        assert!(capabilities.cadence);
        assert!(capabilities.missing.is_empty());
    }

    #[test]
    fn the_three_sensor_services_are_classified_and_never_controllable() {
        assert_eq!(
            role_from_characteristics(&uuids(&[sensor::HEART_RATE_MEASUREMENT])),
            Ok(PeripheralRole::HeartRate)
        );
        assert_eq!(
            role_from_characteristics(&uuids(&[sensor::CYCLING_POWER_MEASUREMENT])),
            Ok(PeripheralRole::CyclingPower)
        );
        assert_eq!(
            role_from_characteristics(&uuids(&[sensor::CSC_MEASUREMENT])),
            Ok(PeripheralRole::SpeedCadence)
        );
        for role in [
            PeripheralRole::HeartRate,
            PeripheralRole::CyclingPower,
            PeripheralRole::SpeedCadence,
        ] {
            assert!(!role.controllable(), "{role:?} is read-only (DEV-02)");
            let capabilities = role.capabilities();
            assert!(
                !capabilities.control,
                "{role:?} reports no control capability"
            );
            assert!(capabilities.missing.is_empty());
            assert_eq!(capabilities.read_only_reason(), None);
        }
        let heart_rate =
            capabilities_from_characteristics(&uuids(&[sensor::HEART_RATE_MEASUREMENT]), None);
        assert!(heart_rate.heart_rate);
        assert!(!heart_rate.power);
        assert!(PeripheralRole::CyclingPower.capabilities().power);
        let speed_cadence =
            capabilities_from_characteristics(&uuids(&[sensor::CSC_MEASUREMENT]), None);
        assert!(speed_cadence.cadence && speed_cadence.speed);
    }

    #[test]
    fn an_unknown_service_is_refused_and_incomplete_ftms_is_reported_not_refused() {
        // Missing Control Point (DEV-01): still a trainer, capabilities say
        // read-only. Missing Indoor Bike Data is named as missing too.
        let no_control = uuids(&[ftms::FEATURE, ftms::INDOOR_BIKE_DATA]);
        assert_eq!(
            role_from_characteristics(&no_control),
            Ok(PeripheralRole::Trainer)
        );
        let no_data = uuids(&[ftms::FEATURE, ftms::CONTROL_POINT]);
        assert_eq!(
            role_from_characteristics(&no_data),
            Ok(PeripheralRole::Trainer)
        );
        let capabilities =
            capabilities_from_characteristics(&no_data, ftms::parse_feature(&feature_bytes(0, 0)));
        assert!(
            capabilities
                .missing
                .contains(sb_ports::MissingCharacteristics::INDOOR_BIKE_DATA)
        );

        assert_eq!(
            role_from_characteristics(&uuids(&[
                "0000180a-0000-1000-8000-00805f9b34fb", // Device Information
            ])),
            Err(sb_ports::PortError::Unsupported("no supported service"))
        );
        assert_eq!(
            role_from_characteristics(&uuids(&[])),
            Err(sb_ports::PortError::Unsupported("no supported service"))
        );
    }

    #[test]
    fn scan_services_map_to_the_discovery_kind_and_unknown_services_are_refused() {
        let services = |list: &[&str]| -> Vec<String> {
            list.iter().map(|service| (*service).to_string()).collect()
        };
        let cases = [
            (
                ftms::SERVICE,
                PeripheralRole::Trainer,
                sb_ports::DeviceKind::Trainer,
            ),
            (
                sensor::HEART_RATE_SERVICE,
                PeripheralRole::HeartRate,
                sb_ports::DeviceKind::HeartRate,
            ),
            (
                sensor::CYCLING_POWER_SERVICE,
                PeripheralRole::CyclingPower,
                sb_ports::DeviceKind::CyclingPower,
            ),
            (
                sensor::CSC_SERVICE,
                PeripheralRole::SpeedCadence,
                sb_ports::DeviceKind::SpeedCadence,
            ),
        ];
        for (service, role, kind) in cases {
            let found = role_from_services(&services(&[service]));
            assert_eq!(found, Some(role), "service {service}");
            assert_eq!(found.map(PeripheralRole::kind), Some(kind));
            assert_eq!(
                kind.word(),
                sb_ports::DeviceKind::parse(kind.word()).unwrap().word()
            );
        }
        // A device-information-only advertisement and an empty list are
        // refused, not guessed.
        assert_eq!(
            role_from_services(&services(&["0000180a-0000-1000-8000-00805f9b34fb"])),
            None
        );
        assert_eq!(role_from_services(&services(&[])), None);
    }

    #[test]
    fn an_os_refusal_is_classified_as_contention_not_kept_as_raw_text() {
        // BlueZ / DBus refusals a held adapter or device reports.
        assert_eq!(
            classify_contention("org.bluez.Error.InProgress"),
            Some("adapter busy")
        );
        assert_eq!(
            classify_contention("Operation already in progress"),
            Some("adapter busy")
        );
        assert_eq!(
            classify_contention("PermissionDenied"),
            Some("access denied")
        );
        assert_eq!(
            classify_contention("AuthenticationFailed"),
            Some("authentication failed")
        );
        assert_eq!(
            classify_contention("Device already connected"),
            Some("device busy")
        );
        assert_eq!(classify_contention("Resource busy"), Some("adapter busy"));
        // Errors that prove nothing about another program stay unclassified:
        // a timeout alone never claims a conflict (#286).
        assert_eq!(classify_contention("timed out after 2000 ms"), None);
        assert_eq!(classify_contention("device not found"), None);
        assert_eq!(classify_contention("not connected"), None);
    }

    /// DEV-01 / PLT-19 (F3): a scan, connect or pair failure is classified
    /// into one word of the shared vocabulary — every real OS/stack refusal
    /// text has its word, and an unnamed one answers `unknown` instead of
    /// leaking the text.
    #[test]
    fn dev01_a_connect_or_scan_failure_is_classified_into_the_shared_vocabulary() {
        use sb_domain::DeviceFailure;
        let cases = [
            (
                "org.bluez.Error.InProgress",
                DeviceFailure::BusyOtherProgram,
            ),
            (
                "Operation already in progress",
                DeviceFailure::BusyOtherProgram,
            ),
            ("Resource busy", DeviceFailure::BusyOtherProgram),
            ("AuthenticationFailed", DeviceFailure::BusyOtherProgram),
            ("Device already connected", DeviceFailure::BusyOtherProgram),
            ("PermissionDenied", DeviceFailure::PermissionDenied),
            (
                "org.bluez.Error.NotPermitted",
                DeviceFailure::PermissionDenied,
            ),
            (
                "org.bluez.Error.NotAuthorized",
                DeviceFailure::PermissionDenied,
            ),
            ("No free connection slot", DeviceFailure::OutOfSlots),
            ("Too many connections", DeviceFailure::OutOfSlots),
            // DEV-14 (F4): the controller's own out-of-resources wordings
            // (HCI 0x09/0x0d/0x07, BlueZ mgmt 0x07, kernel ENOBUFS).
            (
                "ble: D-Bus error: org.bluez.Error.Failed: Connection limit exceeded",
                DeviceFailure::OutOfSlots,
            ),
            (
                "Connection Rejected due to Limited Resources",
                DeviceFailure::OutOfSlots,
            ),
            ("No Resources", DeviceFailure::OutOfSlots),
            ("Memory Capacity Exceeded", DeviceFailure::OutOfSlots),
            ("No buffer space available", DeviceFailure::OutOfSlots),
            ("No Bluetooth adapter available", DeviceFailure::NoAdapter),
            ("NoAdapterAvailable", DeviceFailure::NoAdapter),
            ("Device not found", DeviceFailure::NotFound),
            (
                "org.freedesktop.DBus.Error.UnknownObject",
                DeviceFailure::NotFound,
            ),
            ("Timed out after 30s", DeviceFailure::Timeout),
            (
                "The operation is not supported: bonding",
                DeviceFailure::Unsupported,
            ),
            (
                "The device rejected the connection",
                DeviceFailure::DeviceRejected,
            ),
            (
                "ble: D-Bus error: org.bluez.Error.Failed",
                DeviceFailure::Unknown,
            ),
            ("", DeviceFailure::Unknown),
        ];
        for (text, reason) in cases {
            assert_eq!(classify_failure(text), reason, "{text}");
        }
    }

    /// F4: a slot-limit refusal is never worded as another program holding
    /// the adapter, even when the stack adds the word "busy" to it.
    #[test]
    fn f4_a_slot_limit_refusal_is_never_classified_as_contention() {
        use sb_domain::DeviceFailure;
        let reason = classify_failure("Connection limit reached: resource busy");
        assert_eq!(reason, DeviceFailure::OutOfSlots);
        assert!(!reason.retryable());
        assert_eq!(
            classify_failure("No free connection slot"),
            DeviceFailure::OutOfSlots
        );
        // DEV-14 (F4): the contention classifier answers nothing for any of
        // them — the limit is the adapter's, not another program's.
        for text in [
            "Connection limit reached: resource busy",
            "No free connection slot",
            "org.bluez.Error.Failed: Connection limit exceeded",
            "Connection Rejected due to Limited Resources",
            "Memory Capacity Exceeded",
        ] {
            assert_eq!(classify_contention(text), None, "{text}");
        }
        // A plain busy answer about the adapter itself is still contention.
        assert_eq!(classify_contention("Resource busy"), Some("adapter busy"));
    }

    #[test]
    fn a_radios_i16_rssi_is_clamped_into_the_ports_i8_range() {
        assert_eq!(clamp_rssi(None), None);
        assert_eq!(clamp_rssi(Some(-58)), Some(-58));
        assert_eq!(clamp_rssi(Some(0)), Some(0));
        // Out-of-range readings clamp to the i8 bounds instead of wrapping.
        assert_eq!(clamp_rssi(Some(127)), Some(127));
        assert_eq!(clamp_rssi(Some(128)), Some(127));
        assert_eq!(clamp_rssi(Some(1_000)), Some(127));
        assert_eq!(clamp_rssi(Some(-128)), Some(-128));
        assert_eq!(clamp_rssi(Some(-129)), Some(-128));
        assert_eq!(clamp_rssi(Some(-30_000)), Some(-128));
    }
}
