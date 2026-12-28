//! The store a use case writes through (NFR-33, DEV-11).
//!
//! The SQLite store is one object behind the ride log, the remembered devices
//! and the settings ports; the use cases take it once so that a remembered
//! reconnect which answered under a changed platform address updates the
//! remembered row, the source priority and the source-change record in one
//! place (device report F5) instead of borrowing the same store twice.

use crate::remembered::RememberedDevicesPort;
use crate::ride_log::RideLogPort;
use crate::settings::SettingsPort;

/// The one store behind the ride log, the remembered devices and the settings.
///
/// Blanket-implemented for every store that is all three, so a caller hands
/// the concrete store (the SQLite store, the in-memory double) to
/// [`crate::SessionPorts`] without naming the three ports again.
pub trait SessionStore: RideLogPort + RememberedDevicesPort + SettingsPort {}

impl<T: RideLogPort + RememberedDevicesPort + SettingsPort> SessionStore for T {}
