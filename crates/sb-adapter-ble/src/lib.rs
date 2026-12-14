//! Direct BLE adapter (FTMS), behind `sb_ports::TrainerPort`.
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
//! Without the `ble` feature the crate is empty and `AVAILABLE` is false: a
//! build with no radio is a build, not an error (PLT-12).

#![forbid(unsafe_code)]

/// Whether this build carries a radio.
pub const AVAILABLE: bool = cfg!(feature = "ble");

/// The FTMS service and the three characteristics the product uses (DEV-01).
pub mod ftms {
    pub const SERVICE: &str = "00001826-0000-1000-8000-00805f9b34fb";
    pub const FEATURE: &str = "00002acc-0000-1000-8000-00805f9b34fb";
    pub const INDOOR_BIKE_DATA: &str = "00002ad2-0000-1000-8000-00805f9b34fb";
    pub const CONTROL_POINT: &str = "00002ad9-0000-1000-8000-00805f9b34fb";

    /// FTMS op codes the product uses.
    pub const OP_REQUEST_CONTROL: u8 = 0x00;
    pub const OP_SET_TARGET_POWER: u8 = 0x05;
    pub const OP_STOP: u8 = 0x08;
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

#[cfg(feature = "ble")]
mod ble;

#[cfg(feature = "ble")]
pub use ble::BleTrainer;

/// A build with no radio. It implements the same port and says so on every
/// call, so a desktop build without Bluetooth is a labelled capability rather
/// than a panic (PLT-12), and the shell wires it without a conditional graph.
pub struct NoRadio;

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
}
