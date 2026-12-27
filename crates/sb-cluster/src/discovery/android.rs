//! The Android discovery slot (plan §5.2, card 4): Android uses the platform
//! `NsdManager` behind the same [`ClusterDiscoveryPort`](sb_ports::ClusterDiscoveryPort)
//! (`sb-adapter-android/src/cluster.rs` + `ClusterDiscovery.kt`). No mDNS
//! stack is compiled into the Android build of this crate; this adapter
//! answers `unavailable` until the bridge is wired.

use sb_ports::{ClusterDiscoveryPort, PeerAdvert, PortError};

/// The Android discovery slot: no mDNS stack in `sb-cluster` on Android.
pub struct AndroidDiscovery;

impl ClusterDiscoveryPort for AndroidDiscovery {
    fn start(&mut self, _advert: PeerAdvert) -> Result<(), PortError> {
        Err(PortError::Unavailable(
            "cluster discovery on Android arrives with the NSD bridge (sb-adapter-android)",
        ))
    }

    fn stop(&mut self) {}

    fn peers(&self) -> Vec<PeerAdvert> {
        Vec::new()
    }
}
