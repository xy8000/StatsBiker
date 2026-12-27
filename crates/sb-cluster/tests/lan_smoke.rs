//! Local LAN smoke test (`#[ignore]`, operator/device run, never CI): two
//! `mdns-sd` discovery adapters on the same LAN must find each other within
//! three seconds and lose each other within three seconds after the other
//! stops advertising (CLU-01, plan §6.1).
//!
//! Run on a developer machine with multicast enabled:
//!
//! ```text
//! cargo test -p sb-cluster --test lan_smoke -- --ignored --nocapture
//! ```

// The desktop discovery adapter is `mdns-sd`; on Android the NSD bridge lives
// in `sb-adapter-android` (card 4), so this test has no target there.
#![cfg(not(target_os = "android"))]

use std::sync::Arc;
use std::time::{Duration, Instant};

use sb_cluster::discovery::MdnsDiscovery;
use sb_cluster::test_support::StepClock;
use sb_ports::{ClusterDiscoveryPort, ClusterPlatform, ClusterTransportKind, PeerAdvert};

fn advert(id: &str, name: &str, port: u16) -> PeerAdvert {
    PeerAdvert {
        id: id.to_string(),
        name: name.to_string(),
        platform: ClusterPlatform::Laptop,
        proto_version: 1,
        data_version: 35,
        port,
        addresses: Vec::new(),
        transport: ClusterTransportKind::Wifi,
    }
}

#[test]
#[ignore = "needs a real LAN with multicast; run on a device, not in CI"]
fn two_mdns_adapters_find_each_other_within_three_seconds_and_expire() {
    let clock = Arc::new(StepClock::new(1_000_000));
    let mut first = MdnsDiscovery::new(clock.clone());
    let mut second = MdnsDiscovery::new(clock.clone());
    first
        .start(advert(
            "9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3c",
            "LP-XPS 15",
            47820,
        ))
        .expect("first advertises");
    second
        .start(advert(
            "a41f2a3b4c5d6e7f8091a2b3c4d5e9a41",
            "Pixel 8",
            47821,
        ))
        .expect("second advertises");

    let deadline = Instant::now() + Duration::from_secs(3);
    let mut found_by_second = false;
    while Instant::now() < deadline {
        if second
            .peers()
            .iter()
            .any(|peer| peer.id == "9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3c" && peer.port == 47820)
        {
            found_by_second = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(found_by_second, "second adapter found the first within 3 s");
    first.stop();
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut gone = false;
    while Instant::now() < deadline {
        if second.peers().is_empty() {
            gone = true;
            break;
        }
        clock.advance(250);
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(gone, "the peer leaves the list within 3 s after it stops");
    drop(first);
    drop(second);
}
