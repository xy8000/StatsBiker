//! The single device port (PLT-18, ADR-0003).
//!
//! Everything the product can do to or hear from a peripheral goes through
//! these methods. Direct BLE, the laptop bridge, ANT+ (v0.3) and the fault
//! simulator are four implementations of one contract; swapping one for another
//! changes no line above this file.
//!
//! Note what is *absent*: no characteristic UUIDs, no GATT, no `async fn`, no
//! callbacks, no `btleplug` type. A trainer that writes a target is a function
//! that returns `Ack` or an error, and a trainer that streams is a function
//! you call for the next value. That is why the same contract suite (NFR-56)
//! runs against every adapter, including an in-memory one.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sb_domain::{DeviceId, DeviceState, GearLevel, Millis, SourceId, Watt};

use crate::error::PortError;

/// What kind of peripheral discovery found (DEV-01, DEV-02; BE-46, A-BLE-3).
///
/// The wire words are the contract's lower-case literals: `trainer`,
/// `heartRate`, `cyclingPower`, `speedCadence`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceKind {
    /// A trainer advertising FTMS (`0x1826`).
    Trainer,
    /// A heart rate strap (`0x180D`).
    HeartRate,
    /// A cycling power meter (`0x1818`).
    CyclingPower,
    /// A cycling speed and cadence sensor (`0x1816`).
    SpeedCadence,
}

impl DeviceKind {
    /// Every kind in the fixed order the contract words name.
    pub const ALL: [DeviceKind; 4] = [
        DeviceKind::Trainer,
        DeviceKind::HeartRate,
        DeviceKind::CyclingPower,
        DeviceKind::SpeedCadence,
    ];

    /// The stable wire word (`trainer`, `heartRate`, `cyclingPower`,
    /// `speedCadence`).
    pub const fn word(self) -> &'static str {
        match self {
            DeviceKind::Trainer => "trainer",
            DeviceKind::HeartRate => "heartRate",
            DeviceKind::CyclingPower => "cyclingPower",
            DeviceKind::SpeedCadence => "speedCadence",
        }
    }

    /// Parse the wire word back; any other value is `None` (outside the
    /// contract, refused before the use case runs).
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "trainer" => Some(DeviceKind::Trainer),
            "heartRate" => Some(DeviceKind::HeartRate),
            "cyclingPower" => Some(DeviceKind::CyclingPower),
            "speedCadence" => Some(DeviceKind::SpeedCadence),
            _ => None,
        }
    }
}

/// One device as discovery found it, before connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredTrainer {
    pub id: DeviceId,
    /// The name the platform advertises; display only (DEV-01).
    pub name: String,
    /// What the peripheral is (BE-46): a trainer or one of the DEV-02
    /// sensors. The scan list labels a row from this, never from its
    /// capabilities (which are settled at connect).
    pub kind: DeviceKind,
    /// `false` means the peripheral is read-only: it advertises FTMS without
    /// Control Point (DEV-01) or it is a sensor (heart rate, cycling power,
    /// speed and cadence — DEV-02). The adapter labels it rather than failing
    /// the ride. Note that a trainer advertises FTMS and its Control Point is
    /// settled at connect: a real scan cannot know yet whether the device is
    /// controllable, so `controllable` is `true` for every FTMS peripheral
    /// until the connect answer names the missing characteristic.
    pub controllable: bool,
    /// The link signal the platform last reported for this peripheral, in
    /// dBm, `None` when it reported no reading (BE-46, A-BLE-3). The UI
    /// renders a word through [`sb_domain::signal_word`], never a raw number.
    pub rssi: Option<i8>,
}

/// One characteristic or Feature capability the device in hand lacks
/// (DEV-01). The adapter reports it at connect so the pre-ride check can name
/// it before the ride starts, instead of discovering it by failing a write
/// (PLT-12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingCharacteristic {
    /// The FTMS Feature characteristic (`0x2ACC`) is absent or unreadable:
    /// the capabilities are unknown.
    Feature,
    /// The Indoor Bike Data characteristic (`0x2AD2`) is absent: no reading
    /// stream.
    IndoorBikeData,
    /// The Control Point characteristic (`0x2AD9`) is absent: the trainer is
    /// read-only and recording still works.
    ControlPoint,
    /// The Feature characteristic does not support the power target setting:
    /// ERG is unavailable.
    TargetPower,
    /// The Feature characteristic does not support the resistance target
    /// setting: resistance control is unavailable.
    TargetResistance,
    /// The Feature characteristic does not support the indoor bike simulation
    /// parameters: SIM is unavailable.
    Simulation,
}

impl MissingCharacteristic {
    /// The stable wire word the pre-ride check names (`controlPoint`, …).
    pub const fn word(self) -> &'static str {
        match self {
            Self::Feature => "feature",
            Self::IndoorBikeData => "indoorBikeData",
            Self::ControlPoint => "controlPoint",
            Self::TargetPower => "targetPower",
            Self::TargetResistance => "targetResistance",
            Self::Simulation => "simulation",
        }
    }

    /// The reason phrase quoted on a read-only capability label, on a refused
    /// control write and on the pre-ride check (DEV-01).
    pub const fn reason(self) -> &'static str {
        match self {
            Self::Feature => "FTMS Feature missing",
            Self::IndoorBikeData => "FTMS Indoor Bike Data missing",
            Self::ControlPoint => "FTMS Control Point missing",
            Self::TargetPower => "FTMS Power Target Setting missing",
            Self::TargetResistance => "FTMS Resistance Target Setting missing",
            Self::Simulation => "FTMS Indoor Bike Simulation Parameters missing",
        }
    }
}

/// A set of missing capabilities (DEV-01). Kept as a small bit set so
/// [`Capabilities`] stays `Copy` and cheap across the port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MissingCharacteristics(u8);

impl MissingCharacteristics {
    pub const NONE: Self = Self(0);
    pub const FEATURE: Self = Self(1 << 0);
    pub const INDOOR_BIKE_DATA: Self = Self(1 << 1);
    pub const CONTROL_POINT: Self = Self(1 << 2);
    pub const TARGET_POWER: Self = Self(1 << 3);
    pub const TARGET_RESISTANCE: Self = Self(1 << 4);
    pub const SIMULATION: Self = Self(1 << 5);

    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Every missing item in its fixed display order.
    pub fn items(self) -> impl Iterator<Item = MissingCharacteristic> {
        const ALL: [(MissingCharacteristics, MissingCharacteristic); 6] = [
            (
                MissingCharacteristics::FEATURE,
                MissingCharacteristic::Feature,
            ),
            (
                MissingCharacteristics::INDOOR_BIKE_DATA,
                MissingCharacteristic::IndoorBikeData,
            ),
            (
                MissingCharacteristics::CONTROL_POINT,
                MissingCharacteristic::ControlPoint,
            ),
            (
                MissingCharacteristics::TARGET_POWER,
                MissingCharacteristic::TargetPower,
            ),
            (
                MissingCharacteristics::TARGET_RESISTANCE,
                MissingCharacteristic::TargetResistance,
            ),
            (
                MissingCharacteristics::SIMULATION,
                MissingCharacteristic::Simulation,
            ),
        ];
        ALL.into_iter()
            .filter(move |(flag, _)| self.contains(*flag))
            .map(|(_, item)| item)
    }
}

/// The fallback reason on a read-only trainer that reports `control == false`
/// without naming a missing characteristic (DEV-01).
pub const READ_ONLY_TRAINER_REASON: &str = "trainer is read-only";

/// Where a chest strap says it is worn, from the standard GATT Body Sensor
/// Location characteristic (`0x2A38`, HR-Tracker #236). The wire words match
/// the contract's lower-case literals: `other`, `chest`, `wrist`, `finger`,
/// `hand`, `earLobe`, `foot`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyLocation {
    Other,
    Chest,
    Wrist,
    Finger,
    Hand,
    EarLobe,
    Foot,
}

impl BodyLocation {
    /// Every location in the characteristic's byte order (0…=6).
    pub const ALL: [BodyLocation; 7] = [
        BodyLocation::Other,
        BodyLocation::Chest,
        BodyLocation::Wrist,
        BodyLocation::Finger,
        BodyLocation::Hand,
        BodyLocation::EarLobe,
        BodyLocation::Foot,
    ];

    /// The stable wire word (`other`, `chest`, …).
    pub const fn word(self) -> &'static str {
        match self {
            BodyLocation::Other => "other",
            BodyLocation::Chest => "chest",
            BodyLocation::Wrist => "wrist",
            BodyLocation::Finger => "finger",
            BodyLocation::Hand => "hand",
            BodyLocation::EarLobe => "earLobe",
            BodyLocation::Foot => "foot",
        }
    }

    /// Parse the Body Sensor Location byte: `0…=6` map to the seven places;
    /// any other value is `None` — never guessed (HR-Tracker #236).
    pub fn from_byte(byte: u8) -> Option<Self> {
        Self::ALL.get(usize::from(byte)).copied()
    }
}

/// The standard-GATT facts a sensor reports at connect (HR-Tracker #236):
/// Battery Level (`0x180F` / `0x2A19`, `0…=100`) and Body Sensor Location
/// (`0x2A38`). Both are optional — a model may not expose them — so a failed,
/// timed-out or absent read is `None`, never a connect failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SensorFacts {
    /// Battery level in percent (`0…=100`), `None` when not reported.
    pub battery_percent: Option<u8>,
    /// Where the sensor is worn, `None` when not reported or unknown.
    pub body_location: Option<BodyLocation>,
}

/// What a connected device can do. Decided once, at connect, and reported to
/// the UI as capability rather than discovered by failing a write (PLT-12).
///
/// `missing` names what the device in hand lacks (DEV-01): a trainer without
/// Control Point is `control == false` with
/// `missing.contains(MissingCharacteristics::CONTROL_POINT)`, its immutable
/// reason is [`Capabilities::read_only_reason`], and recording is still
/// allowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    pub control: bool,
    pub simulation: bool,
    pub resistance: bool,
    pub power: bool,
    pub cadence: bool,
    pub heart_rate: bool,
    pub speed: bool,
    /// What the device lacks (DEV-01); empty for a complete trainer.
    pub missing: MissingCharacteristics,
    /// Standard-GATT sensor facts reported with the connect answer
    /// (HR-Tracker #236): battery percent and body sensor location. Both
    /// `None` for a trainer and for any sensor that does not report them.
    pub sensor: SensorFacts,
}

impl Capabilities {
    /// The labelled reason a trainer with these capabilities is read-only
    /// (DEV-01), or `None` when it accepts control writes or is a read-only
    /// sensor with nothing missing. Derived from `missing` so the label and
    /// the reason cannot disagree.
    pub fn read_only_reason(&self) -> Option<&'static str> {
        if self.control {
            return None;
        }
        [
            (
                MissingCharacteristics::CONTROL_POINT,
                MissingCharacteristic::ControlPoint,
            ),
            (
                MissingCharacteristics::TARGET_POWER,
                MissingCharacteristic::TargetPower,
            ),
            (
                MissingCharacteristics::FEATURE,
                MissingCharacteristic::Feature,
            ),
        ]
        .into_iter()
        .find(|(flag, _)| self.missing.contains(*flag))
        .map(|(_, item)| item.reason())
    }
}

/// A write that the device acknowledged, with the moment it acknowledged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ack {
    pub at: Millis,
}

/// One reading as the port delivers it, before the ride assigns a sequence
/// number and a ride-relative time. Deliberately not `sb_domain::Sample`: the
/// sequence is a property of the log, not of the device.
///
/// A sensor connected independently of the trainer (DEV-02, BE-13) delivers
/// its reading under `SourceId(device, metric)`: the metric names what the
/// tick is a reading of and the matching value field is the one that is set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleTick {
    pub source: SourceId,
    pub at: Millis,
    pub power: Option<Watt>,
    pub cadence_rpm: Option<u8>,
    pub heart_rate_bpm: Option<u8>,
    /// Whole km/h from a speed-capable sensor (`SourceId(device,
    /// Metric::Speed)`); `None` on a trainer tick.
    pub speed_kmh: Option<u16>,
}

/// The cancellation handle of one in-flight scan (ISSUE-235).
///
/// `Stop scan` on the Pair surface sets it from another thread while the scan
/// call is still waiting; the adapter then ends its wait early and answers the
/// devices that advertised so far — a cancelled scan is a short scan, not an
/// error. Clone the handle to keep a setter beside the running call; a fresh
/// handle starts uncancelled and can be reset for the next scan.
#[derive(Debug, Clone, Default)]
pub struct ScanCancel {
    cancelled: Arc<AtomicBool>,
}

impl ScanCancel {
    /// A fresh, uncancelled handle.
    pub fn new() -> Self {
        Self::default()
    }

    /// Ask the scan to finish now (the waiting call answers promptly).
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Clear the request so the next scan on this handle runs its full window.
    pub fn reset(&self) {
        self.cancelled.store(false, Ordering::SeqCst);
    }

    /// Whether a cancel was requested.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// The handle of one scan window that can be waited out without the `&mut
/// self` borrow of the port (ISSUE-247).
///
/// A shell that must not hold its own lock across the scan window takes the
/// handle, drops every lock and waits here; the adapter keeps its worker and
/// its queue underneath. Adapters that answer at once (the simulator, test
/// doubles) return `None` from [`TrainerPort::scan_handle`] and keep the
/// under-lock path — nothing waits there.
pub trait ScanHandle: Send + Sync {
    /// Wait out one scan window of `timeout`, ending early when `cancel`
    /// fires, and answer the devices seen so far — the same contract as
    /// [`TrainerPort::scan_cancellable`].
    fn wait(
        &self,
        timeout: Duration,
        cancel: ScanCancel,
    ) -> Result<Vec<DiscoveredTrainer>, PortError>;
}

/// The identity a remembered device is looked up by (DEV-11, DEV-13, device
/// report F5): the platform address it was last seen under, the advertised
/// name it was remembered with and the kind of peripheral it is.
///
/// A Bluetooth LE transport address can change between sessions (a random or
/// rotating address); the name and the kind are what stays. The adapter looks
/// for the stored id first and falls back to a peripheral advertising the same
/// name **and** the same kind, so a device that comes back under a new address
/// reconnects without being forgotten and paired again. A name that is only the
/// old platform address (a peripheral without a GAP name) is no identity and
/// never matches another address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RememberedIdentity {
    /// The stored platform id the device last answered under.
    pub id: DeviceId,
    /// The advertised display name the device was remembered with.
    pub name: String,
    /// The kind of peripheral the remembered role names (DEV-01, DEV-02).
    pub kind: DeviceKind,
}

/// What a remembered connect answered (DEV-11, report F5): the platform id the
/// device actually answered under — its stored id, or the new address it
/// advertises under now — and the capabilities of the link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RememberedConnect {
    /// The platform id the connected link is held under.
    pub id: DeviceId,
    /// The capabilities the connect answered with (DEV-01, BE-14).
    pub capabilities: Capabilities,
}

/// The one port every radio sits behind.
pub trait TrainerPort {
    /// Scan for `timeout`, returning what advertised. Must not block longer
    /// than the timeout plus one platform callback.
    fn scan(&mut self, timeout: Duration) -> Result<Vec<DiscoveredTrainer>, PortError>;

    /// Scan for `timeout` like [`TrainerPort::scan`], but finish early when
    /// `cancel` fires and answer the devices seen so far (ISSUE-235): `Stop
    /// scan` must end the waiting scan, not only ignore its answer. An adapter
    /// that cannot cancel keeps the default body — a plain `scan` (the
    /// simulator answers at once).
    fn scan_cancellable(
        &mut self,
        timeout: Duration,
        cancel: ScanCancel,
    ) -> Result<Vec<DiscoveredTrainer>, PortError> {
        let _ = cancel;
        self.scan(timeout)
    }

    /// An out-of-band handle for [`TrainerPort::scan_cancellable`], or `None`
    /// when the adapter has no window to wait out (ISSUE-247). The default
    /// `None` keeps every at-once adapter (the simulator, test doubles) on
    /// the under-lock path; a radio whose scan blocks returns a handle so the
    /// shell can drop its lock for the window and serve every other command.
    fn scan_handle(&self) -> Option<Arc<dyn ScanHandle>> {
        None
    }

    /// Connect and move to `DeviceState::Ready`. The adapter records every
    /// attempt itself (DEV-07); the caller only sees the outcome.
    fn connect(&mut self, id: &DeviceId) -> Result<Capabilities, PortError>;

    /// Connect a **remembered** device (DEV-11, DEV-13, report F5): like
    /// [`TrainerPort::connect`], but the adapter first looks for the device
    /// advertising right now and only hands it to the radio once it answers. A
    /// device that is merely in the adapter's cache (switched off) is refused
    /// as `NotFound` after the short lookup instead of holding the radio in
    /// its connect timeout (device report F1). A device that advertises under
    /// a changed platform address is found by its remembered name and kind,
    /// and the answer names the id it actually answered under, so the caller
    /// can update the stored identity (report F5). Adapters without a cache
    /// behind their connect keep the default body.
    fn connect_remembered(
        &mut self,
        remembered: &RememberedIdentity,
    ) -> Result<RememberedConnect, PortError> {
        self.connect(&remembered.id)
            .map(|capabilities| RememberedConnect {
                id: remembered.id.clone(),
                capabilities,
            })
    }

    /// FTMS Request Control, or the platform equivalent. Called on connect and
    /// after every reconnect (DEV-07).
    fn request_control(&mut self) -> Result<(), PortError>;

    /// Write an ERG target. One command in flight; the adapter enforces the 2 s
    /// response timeout and maps the device's refusal code into `PortError`.
    fn set_target(&mut self, target: Watt) -> Result<Ack, PortError>;

    /// Release the setpoint (Sim, pause-free exit). DEV-08, WKT-18.
    ///
    /// Release is idempotent where there is nothing to release: with no
    /// trainer link (never connected, sensor-only, disconnected or a lost
    /// link) the call succeeds without a wire write, so the ERG → SIM switch
    /// works while the trainer is away. A linked trainer that is read-only
    /// (DEV-01) refuses with its labelled reason, and a release write that
    /// fails on a connected link returns the error.
    fn release(&mut self) -> Result<(), PortError>;

    /// Write the SIM gear (WKT-26, operator decision 2026-12-23): the
    /// `RESISTANCE n / 9` command of a free ride, `0` = no resistance. It is
    /// not a setpoint — no ERG target is written and none is enforced — and
    /// it goes through the control point like every other control write: a
    /// read-only trainer refuses it with its labelled reason, a trainer
    /// without the resistance target with
    /// [`MissingCharacteristic::TargetResistance`]'s reason.
    fn set_gear(&mut self, gear: GearLevel) -> Result<Ack, PortError>;

    /// The current state of the DEV-05 machine, readable at any time.
    fn state(&self) -> DeviceState;

    /// Drain one reading, waiting at most `wait`. `Ok(None)` means "nothing
    /// arrived", which is a fact the use case turns into a gap decision
    /// (DEV-06) — never an error.
    ///
    /// A reading is a level value (watts, bpm, rpm), not an event: an adapter
    /// that receives notifications faster than the consumer polls answers the
    /// newest reading per source and lets a newer one supersede an older
    /// unread one, so no stale backlog delays the value the screen shows
    /// (ISSUE-250). Consecutive polls answer the sources in turn, one source
    /// each, and a newer reading of a different metric of the same device (a
    /// speed and cadence frame) is a source of its own.
    fn poll_sample(&mut self, wait: Duration) -> Result<Option<SampleTick>, PortError>;

    /// Disconnect every link: no stream, no write and no reading any more.
    /// Session teardown, and the counterpart of [`Self::disconnect_device`] for
    /// an adapter's whole link set.
    fn disconnect(&mut self) -> Result<(), PortError>;

    /// Disconnect `device` only and leave every other link streaming (DEV-11,
    /// DEV-04): forgetting one device drops that device's link, not the
    /// trainer's or another sensor's. The port state stays as it is while any
    /// link is left and moves to `Closed` with the last link, a queued reading
    /// of the disconnected device is dropped, and an id the port holds no link
    /// to is a no-op (`Ok(())`, like [`Self::release`] with nothing to
    /// release).
    fn disconnect_device(&mut self, device: &DeviceId) -> Result<(), PortError>;

    /// The devices the port currently holds a link to (HR-Tracker #236, B1):
    /// the trainer and every connected sensor. The registry sync marks a
    /// sensor with a dropped link `lost` from this answer, because a strap
    /// that is taken off ends its notification stream without a ride poll
    /// noticing it. A dropped link is not listed here.
    fn linked_devices(&mut self) -> Vec<DeviceId>;
}

/// Marker for adapters that are transport-only and hold no domain state; the
/// contract suite asserts this set of methods is the entire surface. The tenth
/// method is `scan_cancellable` (ISSUE-235), which has a default body so the
/// nine-method contract is unchanged for adapters that cannot cancel. The
/// eleventh is `linked_devices` (HR-Tracker #236, B1). The twelfth is
/// `scan_handle` (ISSUE-247), also defaulted to `None` so an at-once adapter
/// changes nothing. The thirteenth is `disconnect_device` (device report F6):
/// forgetting one device must not drop every link.
pub const PORT_METHODS: usize = 13;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_kind_words_are_the_contract_literals_and_parse_back() {
        let words: Vec<&str> = DeviceKind::ALL.iter().map(|kind| kind.word()).collect();
        assert_eq!(
            words,
            vec!["trainer", "heartRate", "cyclingPower", "speedCadence"]
        );
        for kind in DeviceKind::ALL {
            assert_eq!(DeviceKind::parse(kind.word()), Some(kind));
        }
    }

    #[test]
    fn a_scan_cancel_starts_open_cancels_shared_and_resets_for_the_next_scan() {
        let cancel = ScanCancel::new();
        assert!(!cancel.is_cancelled());
        let setter = cancel.clone();
        setter.cancel();
        assert!(cancel.is_cancelled(), "a clone sets the shared handle");
        cancel.reset();
        assert!(!setter.is_cancelled(), "a reset clears the shared handle");
    }

    #[test]
    fn an_unknown_device_kind_word_is_none_not_a_default() {
        assert_eq!(DeviceKind::parse(""), None);
        assert_eq!(DeviceKind::parse("Trainer"), None);
        assert_eq!(DeviceKind::parse("heart_rate"), None);
        assert_eq!(DeviceKind::parse("hr"), None);
        assert_eq!(DeviceKind::parse("power"), None);
    }

    #[test]
    fn body_location_bytes_map_to_the_seven_contract_words_and_nothing_else() {
        let words: Vec<&str> = BodyLocation::ALL.iter().map(|place| place.word()).collect();
        assert_eq!(
            words,
            vec![
                "other", "chest", "wrist", "finger", "hand", "earLobe", "foot"
            ]
        );
        for (byte, place) in BodyLocation::ALL.into_iter().enumerate() {
            assert_eq!(BodyLocation::from_byte(byte as u8), Some(place));
        }
        // Unknown bytes are never guessed (HR-Tracker #236).
        assert_eq!(BodyLocation::from_byte(7), None);
        assert_eq!(BodyLocation::from_byte(255), None);
    }

    #[test]
    fn sensor_facts_default_to_not_reported() {
        let facts = SensorFacts::default();
        assert_eq!(facts.battery_percent, None);
        assert_eq!(facts.body_location, None);
        let capabilities = Capabilities::default();
        assert_eq!(capabilities.sensor, facts);
    }
}
