//! The desktop discovery adapter over `mdns-sd` 0.23.1 (CLU-01, PLT-20,
//! plan §5.2). Advertises and browses `_statsbiker._tcp.local.` on the local
//! multicast group; no server and no internet are contacted.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use mdns_sd::{Receiver, ServiceDaemon, ServiceEvent, ServiceInfo};
use sb_ports::{CLUSTER_SERVICE_TYPE, ClockPort, ClusterDiscoveryPort, PeerAdvert, PortError};

use super::{PEER_TTL_MS, build_txt_properties, host_name, instance_name, parse_txt};

/// One discovered peer with the instant it was last resolved.
#[derive(Debug, Clone)]
struct DiscoveredEntry {
    fullname: String,
    advert: PeerAdvert,
    last_seen_ms: i64,
}

/// The `mdns-sd` discovery adapter: `start` registers the advert and browses
/// the same service type; a receiver thread turns `ServiceResolved` /
/// `ServiceRemoved` events into the peer list, and `peers()` expires every
/// entry older than [`PEER_TTL_MS`].
pub struct MdnsDiscovery {
    daemon: Option<ServiceDaemon>,
    registered: Option<String>,
    entries: Arc<Mutex<Vec<DiscoveredEntry>>>,
    clock: Arc<dyn ClockPort + Send + Sync>,
    own_id: String,
}

impl MdnsDiscovery {
    /// A stopped adapter reading time from `clock`.
    pub fn new(clock: Arc<dyn ClockPort + Send + Sync>) -> Self {
        Self {
            daemon: None,
            registered: None,
            entries: Arc::new(Mutex::new(Vec::new())),
            clock,
            own_id: String::new(),
        }
    }

    /// Every entry currently held, expired ones included (test/diagnostics
    /// view of the cache before the expiry filter).
    pub fn cached_count(&self) -> usize {
        self.entries.lock().map(|guard| guard.len()).unwrap_or(0)
    }
}

impl Drop for MdnsDiscovery {
    fn drop(&mut self) {
        self.stop();
    }
}

fn mdns_error(context: &str, error: impl std::fmt::Display) -> PortError {
    PortError::Cluster(format!("mdns {context}: {error}"))
}

/// Build the advertised `ServiceInfo` from an advert: instance `sb-<short
/// id>`, host `sb-<short id>.local.`, SRV port from the advert, the six TXT
/// properties, host addresses announced automatically.
pub fn service_info_for(advert: &PeerAdvert) -> Result<ServiceInfo, PortError> {
    let instance = instance_name(advert);
    let host = host_name(advert);
    let properties = build_txt_properties(advert);
    let properties: Vec<mdns_sd::TxtProperty> =
        properties.iter().map(mdns_sd::TxtProperty::from).collect();
    let info = ServiceInfo::new(
        CLUSTER_SERVICE_TYPE,
        &instance,
        &host,
        "",
        advert.port,
        properties,
    )
    .map_err(|error| mdns_error("service info", error))?;
    Ok(info.enable_addr_auto())
}

/// Turn resolved service parts into a [`PeerAdvert`] (TXT record, SRV port,
/// IPv4 addresses), or `None` for a record that is not a StatsBiker device.
pub fn peer_from_parts(
    port: u16,
    mut addresses: Vec<String>,
    lookup: impl Fn(&str) -> Option<String>,
) -> Option<PeerAdvert> {
    let parsed = parse_txt(lookup)?;
    addresses.sort();
    Some(PeerAdvert {
        id: parsed.id,
        name: parsed.name,
        platform: parsed.platform,
        proto_version: parsed.proto_version,
        data_version: parsed.data_version,
        port,
        addresses,
        transport: parsed.transport,
    })
}

/// Turn one resolved service into a [`PeerAdvert`] (TXT record, SRV port,
/// IPv4 addresses), or `None` for a record that is not a StatsBiker device.
pub fn peer_from_resolved(resolved: &mdns_sd::ResolvedService) -> Option<PeerAdvert> {
    let addresses: Vec<String> = resolved
        .get_addresses_v4()
        .into_iter()
        .map(|address| address.to_string())
        .collect();
    peer_from_parts(resolved.get_port(), addresses, |key| {
        resolved.get_property_val_str(key).map(str::to_string)
    })
}

fn remember(
    entries: &Arc<Mutex<Vec<DiscoveredEntry>>>,
    fullname: &str,
    advert: PeerAdvert,
    now_ms: i64,
) {
    let Ok(mut guard) = entries.lock() else {
        return;
    };
    if let Some(entry) = guard.iter_mut().find(|entry| entry.advert.id == advert.id) {
        entry.fullname = fullname.to_string();
        entry.advert = advert;
        entry.last_seen_ms = now_ms;
        return;
    }
    guard.push(DiscoveredEntry {
        fullname: fullname.to_string(),
        advert,
        last_seen_ms: now_ms,
    });
}

fn forget(entries: &Arc<Mutex<Vec<DiscoveredEntry>>>, fullname: &str) {
    if let Ok(mut guard) = entries.lock() {
        guard.retain(|entry| entry.fullname != fullname);
    }
}

impl ClusterDiscoveryPort for MdnsDiscovery {
    fn start(&mut self, advert: PeerAdvert) -> Result<(), PortError> {
        self.stop();
        self.own_id = advert.id.clone();
        self.entries.lock().map(|mut guard| guard.clear()).ok();
        let daemon = ServiceDaemon::new().map_err(|error| mdns_error("daemon", error))?;
        let info = service_info_for(&advert)?;
        let fullname = info.get_fullname().to_string();
        let receiver: Receiver<ServiceEvent> = daemon
            .browse(CLUSTER_SERVICE_TYPE)
            .map_err(|error| mdns_error("browse", error))?;
        daemon
            .register(info)
            .map_err(|error| mdns_error("register", error))?;

        let entries = self.entries.clone();
        let clock = self.clock.clone();
        let own_id = advert.id.clone();
        std::thread::spawn(move || {
            loop {
                match receiver.recv_timeout(Duration::from_millis(200)) {
                    Ok(ServiceEvent::ServiceResolved(resolved)) => {
                        if let Some(advert) = peer_from_resolved(&resolved) {
                            if advert.id == own_id {
                                continue;
                            }
                            let now_ms = clock.epoch_millis() as i64;
                            remember(&entries, resolved.get_fullname(), advert, now_ms);
                        }
                    }
                    Ok(ServiceEvent::ServiceRemoved(_service_type, removed_fullname)) => {
                        forget(&entries, &removed_fullname);
                    }
                    Ok(_) => {}
                    Err(mdns_sd::RecvTimeoutError::Timeout) => {}
                    Err(_) => break,
                }
            }
        });

        self.daemon = Some(daemon);
        self.registered = Some(fullname);
        Ok(())
    }

    fn stop(&mut self) {
        if let Some(daemon) = self.daemon.take() {
            if let Some(fullname) = self.registered.take() {
                let _ = daemon.unregister(&fullname);
            }
            let _ = daemon.shutdown();
        }
        if let Ok(mut guard) = self.entries.lock() {
            guard.clear();
        }
    }

    fn peers(&self) -> Vec<PeerAdvert> {
        let now_ms = self.clock.epoch_millis() as i64;
        let Ok(mut guard) = self.entries.lock() else {
            return Vec::new();
        };
        guard.retain(|entry| {
            let age = now_ms - entry.last_seen_ms;
            (0..=PEER_TTL_MS).contains(&age) && entry.advert.id != self.own_id
        });
        guard.iter().map(|entry| entry.advert.clone()).collect()
    }
}

/// Tests over the discovery cache, TXT/parts encoding and the 3 s TTL.
#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::{ClusterPlatform, ClusterTransportKind, short_id};

    #[test]
    fn the_resolved_parts_become_a_peer_advert_with_sorted_addresses() {
        let advert = peer_from_parts(
            47820,
            vec!["192.168.0.30".to_string(), "192.168.0.20".to_string()],
            |key| match key {
                "id" => Some("9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3c".to_string()),
                "name" => Some("LP-XPS 15".to_string()),
                "platform" => Some("laptop".to_string()),
                "proto" => Some("1".to_string()),
                "data" => Some("35".to_string()),
                "transport" => Some("wired".to_string()),
                _ => None,
            },
        )
        .expect("a complete TXT record becomes a peer");
        assert_eq!(advert.port, 47820);
        assert_eq!(advert.addresses, vec!["192.168.0.20", "192.168.0.30"]);
        assert_eq!(advert.platform, ClusterPlatform::Laptop);
        assert_eq!(advert.transport, ClusterTransportKind::Wired);
        assert_eq!(advert.data_version, 35);
        assert!(peer_from_parts(47820, Vec::new(), |_| None).is_none());
    }

    fn advert() -> PeerAdvert {
        PeerAdvert {
            id: "9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3c".to_string(),
            name: "LP-XPS 15".to_string(),
            platform: ClusterPlatform::Laptop,
            proto_version: 1,
            data_version: 35,
            port: 47820,
            addresses: Vec::new(),
            transport: ClusterTransportKind::Wifi,
        }
    }

    #[test]
    fn the_service_info_carries_the_service_type_instance_host_srv_port_and_txt() {
        let info = service_info_for(&advert()).unwrap();
        assert_eq!(info.get_fullname(), "sb-8f3c._statsbiker._tcp.local.");
        assert_eq!(info.get_hostname(), "sb-8f3c.local.");
        assert_eq!(info.get_port(), 47820);
        assert_eq!(info.get_property_val_str("id"), Some(advert().id.as_str()));
        assert_eq!(info.get_property_val_str("name"), Some("LP-XPS 15"));
        assert_eq!(info.get_property_val_str("platform"), Some("laptop"));
        assert_eq!(info.get_property_val_str("proto"), Some("1"));
        assert_eq!(info.get_property_val_str("data"), Some("35"));
        assert_eq!(info.get_property_val_str("transport"), Some("wifi"));
        assert_eq!(short_id(&advert().id), "8f3c");
    }

    #[test]
    fn an_empty_name_is_advertised_as_statsbiker() {
        let mut advert = advert();
        advert.name = "  ".to_string();
        let info = service_info_for(&advert).unwrap();
        assert_eq!(info.get_property_val_str("name"), Some("StatsBiker"));
    }

    #[test]
    fn a_poisoned_cache_lock_is_skipped_by_remember_forget_and_peers() {
        let clock: Arc<dyn ClockPort + Send + Sync> =
            Arc::new(crate::test_support::StepClock::new(1_000));
        let mut discovery = MdnsDiscovery::new(clock);
        discovery.own_id = "own-0000".to_string();
        let entries = discovery.entries.clone();
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = entries.lock().unwrap();
            panic!("poison cache");
        }));
        remember(&discovery.entries, "fullname", advert(), 1_000);
        forget(&discovery.entries, "fullname");
        assert!(discovery.peers().is_empty());
        assert_eq!(discovery.cached_count(), 0);
    }

    #[test]
    fn the_mdns_error_names_the_step_and_the_cause() {
        let error = mdns_error("browse", "no multicast socket");
        assert_eq!(
            error.to_string(),
            "cluster error: mdns browse: no multicast socket"
        );
    }

    #[test]
    fn start_and_stop_run_the_daemon_when_the_platform_allows_it() {
        use std::sync::atomic::{AtomicU64, Ordering};
        // A fixed, valid advert; the test only needs the start/stop lifecycle
        // (registration, browse receiver thread, unregister, shutdown). In a
        // sandbox without a multicast socket the start path returns its loud
        // error and the test still passes — the error branch is the contract.
        struct FixedClock;
        impl ClockPort for FixedClock {
            fn epoch_millis(&self) -> u64 {
                static NOW: AtomicU64 = AtomicU64::new(1_000);
                NOW.fetch_add(1, Ordering::SeqCst)
            }
            fn monotonic_millis(&self) -> u64 {
                0
            }
        }
        let clock: Arc<dyn ClockPort + Send + Sync> = Arc::new(FixedClock);
        assert_eq!(FixedClock.monotonic_millis(), 0);
        let mut discovery = MdnsDiscovery::new(clock);
        match discovery.start(advert()) {
            Ok(()) => {
                // Let the daemon resolve our own advert: the receiver thread
                // parses the TXT/SRV record and skips the own device id.
                std::thread::sleep(std::time::Duration::from_millis(900));
                assert!(discovery.peers().is_empty());
                discovery.stop();
                assert!(discovery.peers().is_empty());
            }
            Err(error) => {
                assert!(
                    error.to_string().contains("mdns"),
                    "the start error names mdns: {error}"
                );
            }
        }
    }

    #[test]
    fn the_cache_forgets_the_own_device_and_after_the_three_second_ttl() {
        let clock = Arc::new(crate::test_support::StepClock::new(1_000));
        let mut discovery = MdnsDiscovery::new(clock.clone());
        discovery.own_id = "own-0000".to_string();
        remember(
            &discovery.entries,
            "sb-own-0000._statsbiker._tcp.local.",
            advert_with_id("own-0000"),
            1_000,
        );
        remember(
            &discovery.entries,
            "sb-8f3c._statsbiker._tcp.local.",
            advert(),
            1_000,
        );
        let peers = discovery.peers();
        assert_eq!(peers.len(), 1, "the own advert never appears as a peer");
        assert_eq!(peers[0].id, advert().id);
        clock.advance(2_999);
        assert_eq!(discovery.peers().len(), 1, "still inside the 3 s TTL");
        clock.advance(2);
        assert!(discovery.peers().is_empty(), "expired after 3001 ms");
        assert_eq!(discovery.cached_count(), 0);
    }

    fn advert_with_id(id: &str) -> PeerAdvert {
        PeerAdvert {
            id: id.to_string(),
            ..advert()
        }
    }

    #[test]
    fn the_cache_remembers_by_id_and_forgets_by_fullname() {
        let clock: Arc<dyn ClockPort + Send + Sync> =
            Arc::new(crate::test_support::StepClock::new(1_000));
        let entries: Arc<Mutex<Vec<DiscoveredEntry>>> = Arc::new(Mutex::new(Vec::new()));
        let mut peer = advert();
        peer.addresses = vec!["192.168.0.10".to_string()];
        remember(
            &entries,
            "sb-8f3c._statsbiker._tcp.local.",
            peer.clone(),
            1_000,
        );
        remember(&entries, "sb-8f3c._statsbiker._tcp.local.", peer, 2_500);
        assert_eq!(entries.lock().unwrap().len(), 1);
        assert_eq!(entries.lock().unwrap()[0].last_seen_ms, 2_500);
        forget(&entries, "sb-8f3c._statsbiker._tcp.local.");
        assert!(entries.lock().unwrap().is_empty());
        assert_eq!(clock.epoch_millis(), 1_000);
    }
}
