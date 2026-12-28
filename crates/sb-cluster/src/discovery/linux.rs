//! The desktop discovery adapter over `mdns-sd` 0.23.1 (CLU-01, PLT-20,
//! plan §5.2). Advertises and browses `_statsbiker._tcp.local.` on the local
//! multicast group; no server and no internet are contacted.
//!
//! A peer's lifetime follows its advertised record, not the arrival of a
//! `ServiceResolved` event (issue 514): `mdns-sd` emits `ServiceResolved` only
//! when a record is first accepted into its cache and `ServiceRemoved` when
//! the record expires or a goodbye arrives, while its browse re-queries on a
//! doubling schedule with no new event for a live record. The receiver thread
//! keeps an entry until `ServiceRemoved` and re-verifies every cached peer's
//! records on a 1 s tick (`mdns-sd` `verify`): the device's answer refreshes
//! the record TTL, no answer flushes the record after the verify deadline and
//! `ServiceRemoved` removes the entry — inside CLU-01's 3 s budget. A removed
//! peer's browse is re-armed so a returning device is resolved again without
//! waiting for the backoff.
//!
//! A resolved advert that is not a StatsBiker device is recorded with its
//! [`AdvertIgnoreReason`] (and cleared again when the advert resolves) so the
//! diagnostics report can show it — a dropped advert is never silent.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use mdns_sd::{Receiver, ServiceDaemon, ServiceEvent, ServiceInfo};
use sb_ports::{
    AdvertIgnoreReason, CLUSTER_SERVICE_TYPE, ClockPort, ClusterDiscoveryPort, IgnoredAdvert,
    PeerAdvert, PortError,
};

use super::{
    RECORD_VERIFY_INTERVAL_MS, RECORD_VERIFY_TIMEOUT_MS, build_txt_properties, host_name,
    instance_name, parse_txt,
};

/// How many dropped adverts the diagnostics list keeps (newest first).
const IGNORED_LIMIT: usize = 16;

/// One discovered peer whose mDNS record `mdns-sd` currently holds, with the
/// instant its records were last handed to `verify` (`None` right after a
/// resolved event, so the next tick verifies it at once).
#[derive(Debug, Clone)]
struct DiscoveredEntry {
    fullname: String,
    advert: PeerAdvert,
    last_verify_ms: Option<i64>,
}

/// The `mdns-sd` discovery adapter: `start` registers the advert and browses
/// the same service type; a receiver thread turns `ServiceResolved` /
/// `ServiceRemoved` events into the peer list, re-verifies each peer's
/// records on the 1 s tick and records dropped adverts with their reason.
pub struct MdnsDiscovery {
    daemon: Option<ServiceDaemon>,
    registered: Option<String>,
    entries: Arc<Mutex<Vec<DiscoveredEntry>>>,
    ignored: Arc<Mutex<Vec<IgnoredAdvert>>>,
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
            ignored: Arc::new(Mutex::new(Vec::new())),
            clock,
            own_id: String::new(),
        }
    }

    /// Every entry currently held (the cache before the own-device filter).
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
/// IPv4 addresses). A record that is not a StatsBiker device — or carries no
/// IPv4 address the cluster could dial — answers the
/// [`AdvertIgnoreReason`] that names the gap.
pub fn peer_from_parts(
    port: u16,
    mut addresses: Vec<String>,
    lookup: impl Fn(&str) -> Option<String>,
) -> Result<PeerAdvert, AdvertIgnoreReason> {
    let parsed = parse_txt(lookup)?;
    if addresses.is_empty() {
        return Err(AdvertIgnoreReason::NoAddress);
    }
    addresses.sort();
    Ok(PeerAdvert {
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
/// IPv4 addresses), or the [`AdvertIgnoreReason`] why it is not one.
pub fn peer_from_resolved(
    resolved: &mdns_sd::ResolvedService,
) -> Result<PeerAdvert, AdvertIgnoreReason> {
    let addresses: Vec<String> = resolved
        .get_addresses_v4()
        .into_iter()
        .map(|address| address.to_string())
        .collect();
    peer_from_parts(resolved.get_port(), addresses, |key| {
        resolved.get_property_val_str(key).map(str::to_string)
    })
}

/// Keep one discovered peer: a resolved event is a record that is fresh now,
/// so the next liveness tick verifies it at once.
fn remember(entries: &Arc<Mutex<Vec<DiscoveredEntry>>>, fullname: &str, advert: PeerAdvert) {
    let Ok(mut guard) = entries.lock() else {
        return;
    };
    if let Some(entry) = guard.iter_mut().find(|entry| entry.advert.id == advert.id) {
        entry.fullname = fullname.to_string();
        entry.advert = advert;
        entry.last_verify_ms = None;
        return;
    }
    guard.push(DiscoveredEntry {
        fullname: fullname.to_string(),
        advert,
        last_verify_ms: None,
    });
}

/// Drop one peer (`ServiceRemoved`: `mdns-sd` reported a goodbye or flushed
/// the record after its freshness deadline passed without an answer).
fn forget(entries: &Arc<Mutex<Vec<DiscoveredEntry>>>, fullname: &str) {
    if let Ok(mut guard) = entries.lock() {
        guard.retain(|entry| entry.fullname != fullname);
    }
}

/// Whether the records of `entry` must be re-verified at `now_ms`: right
/// after a resolved event, then once per [`RECORD_VERIFY_INTERVAL_MS`].
fn verify_due(entry: &mut DiscoveredEntry, now_ms: i64) -> bool {
    match entry.last_verify_ms {
        Some(last) if now_ms - last < RECORD_VERIFY_INTERVAL_MS => false,
        _ => {
            entry.last_verify_ms = Some(now_ms);
            true
        }
    }
}

/// The fullnames the liveness tick at `now_ms` must hand to `mdns-sd`
/// `verify` — every cached peer that is due, each marked as verified.
fn due_verifications(entries: &Arc<Mutex<Vec<DiscoveredEntry>>>, now_ms: i64) -> Vec<String> {
    let Ok(mut guard) = entries.lock() else {
        return Vec::new();
    };
    guard
        .iter_mut()
        .filter_map(|entry| {
            if verify_due(entry, now_ms) {
                Some(entry.fullname.clone())
            } else {
                None
            }
        })
        .collect()
}

/// Record one dropped advert with its reason (newest first, one row per
/// fullname, bounded to [`IGNORED_LIMIT`]).
fn remember_ignored(
    ignored: &Arc<Mutex<Vec<IgnoredAdvert>>>,
    fullname: &str,
    reason: AdvertIgnoreReason,
    now_ms: i64,
) {
    let Ok(mut guard) = ignored.lock() else {
        return;
    };
    guard.retain(|row| row.fullname != fullname);
    guard.insert(
        0,
        IgnoredAdvert {
            fullname: fullname.to_string(),
            reason,
            seen_at_ms: now_ms,
        },
    );
    guard.truncate(IGNORED_LIMIT);
}

/// The advert reads as a StatsBiker device now: its dropped row goes away.
fn forget_ignored(ignored: &Arc<Mutex<Vec<IgnoredAdvert>>>, fullname: &str) {
    if let Ok(mut guard) = ignored.lock() {
        guard.retain(|row| row.fullname != fullname);
    }
}

/// What one `mdns-sd` event asks the receiver thread to do besides the cache
/// bookkeeping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EventAction {
    None,
    /// A service left the list: the browse is re-armed so a returning device
    /// is resolved again within 3 s instead of waiting for the backoff.
    RearmBrowse,
}

/// Apply one resolved advert: a StatsBiker device is remembered (and its old
/// ignore row cleared), anything else is recorded with its reason.
fn apply_resolved(
    fullname: &str,
    parsed: Result<PeerAdvert, AdvertIgnoreReason>,
    own_id: &str,
    entries: &Arc<Mutex<Vec<DiscoveredEntry>>>,
    ignored: &Arc<Mutex<Vec<IgnoredAdvert>>>,
    now_ms: i64,
) {
    match parsed {
        Ok(advert) => {
            if advert.id != own_id {
                forget_ignored(ignored, fullname);
                remember(entries, fullname, advert);
            }
        }
        Err(reason) => remember_ignored(ignored, fullname, reason, now_ms),
    }
}

/// Apply one `mdns-sd` event to the cache: a resolved advert goes through
/// [`apply_resolved`], and a removed service is forgotten.
fn apply_event(
    event: ServiceEvent,
    own_id: &str,
    entries: &Arc<Mutex<Vec<DiscoveredEntry>>>,
    ignored: &Arc<Mutex<Vec<IgnoredAdvert>>>,
    now_ms: i64,
) -> EventAction {
    match event {
        ServiceEvent::ServiceResolved(resolved) => {
            let fullname = resolved.get_fullname().to_string();
            apply_resolved(
                &fullname,
                peer_from_resolved(&resolved),
                own_id,
                entries,
                ignored,
                now_ms,
            );
            EventAction::None
        }
        ServiceEvent::ServiceRemoved(_service_type, removed_fullname) => {
            forget(entries, &removed_fullname);
            EventAction::RearmBrowse
        }
        _ => EventAction::None,
    }
}

impl ClusterDiscoveryPort for MdnsDiscovery {
    fn start(&mut self, advert: PeerAdvert) -> Result<(), PortError> {
        self.stop();
        self.own_id = advert.id.clone();
        self.entries.lock().map(|mut guard| guard.clear()).ok();
        self.ignored.lock().map(|mut guard| guard.clear()).ok();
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
        let ignored = self.ignored.clone();
        let clock = self.clock.clone();
        let own_id = advert.id.clone();
        let verifier = daemon.clone();
        std::thread::spawn(move || {
            let mut receiver = receiver;
            loop {
                match receiver.recv_timeout(Duration::from_millis(200)) {
                    Ok(event) => {
                        let now_ms = clock.epoch_millis() as i64;
                        if apply_event(event, &own_id, &entries, &ignored, now_ms)
                            == EventAction::RearmBrowse
                        {
                            // mdns-sd's browse re-queries back off to minutes;
                            // a peer that returns must show up within 3 s
                            // again (CLU-01), so re-arm the browse here.
                            if let Ok(rearmed) = verifier.browse(CLUSTER_SERVICE_TYPE) {
                                receiver = rearmed;
                            }
                        }
                    }
                    Err(mdns_sd::RecvTimeoutError::Timeout) => {}
                    Err(_) => break,
                }
                let now_ms = clock.epoch_millis() as i64;
                for fullname in due_verifications(&entries, now_ms) {
                    // The answer refreshes the record TTL; without an answer
                    // mdns-sd flushes the record after the deadline and
                    // reports ServiceRemoved — the peer's TTL is the record's.
                    let _ =
                        verifier.verify(fullname, Duration::from_millis(RECORD_VERIFY_TIMEOUT_MS));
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
        if let Ok(mut guard) = self.ignored.lock() {
            guard.clear();
        }
    }

    fn peers(&self) -> Vec<PeerAdvert> {
        let Ok(guard) = self.entries.lock() else {
            return Vec::new();
        };
        guard
            .iter()
            .filter(|entry| entry.advert.id != self.own_id)
            .map(|entry| entry.advert.clone())
            .collect()
    }

    fn ignored_adverts(&self) -> Vec<IgnoredAdvert> {
        self.ignored
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }
}

/// Tests over the discovery cache, the TXT/parts encoding, the record
/// freshness rule (CLU-01, issue 514) and the ignore reasons.
#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::{ClusterPlatform, ClusterTransportKind, short_id};

    fn valid_lookup(key: &str) -> Option<String> {
        match key {
            "id" => Some("9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3c".to_string()),
            "name" => Some("LP-XPS 15".to_string()),
            "platform" => Some("laptop".to_string()),
            "proto" => Some("1".to_string()),
            "data" => Some("35".to_string()),
            "transport" => Some("wired".to_string()),
            _ => None,
        }
    }

    #[test]
    fn the_resolved_parts_become_a_peer_advert_with_sorted_addresses() {
        let advert = peer_from_parts(
            47820,
            vec!["192.168.0.30".to_string(), "192.168.0.20".to_string()],
            valid_lookup,
        )
        .expect("a complete TXT record becomes a peer");
        assert_eq!(advert.port, 47820);
        assert_eq!(advert.addresses, vec!["192.168.0.20", "192.168.0.30"]);
        assert_eq!(advert.platform, ClusterPlatform::Laptop);
        assert_eq!(advert.transport, ClusterTransportKind::Wired);
        assert_eq!(advert.data_version, 35);
        assert_eq!(
            peer_from_parts(47820, Vec::new(), |_| None).unwrap_err(),
            AdvertIgnoreReason::MissingId
        );
    }

    /// The issue 514 finding: `peer_from_resolved` takes IPv4 addresses only.
    /// An advert that carries none is dropped with `no address` — visible on
    /// the diagnostics report instead of a peer row that can never be dialed
    /// (`dial_peer` refuses an empty address list).
    #[test]
    fn an_advert_without_an_ipv4_address_is_ignored_as_no_address() {
        let reason = peer_from_parts(47820, Vec::new(), valid_lookup).unwrap_err();
        assert_eq!(reason, AdvertIgnoreReason::NoAddress);
        assert_eq!(reason.word(), "no address");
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
    fn a_poisoned_cache_lock_is_skipped_by_remember_forget_peers_and_ignored() {
        let clock: Arc<dyn ClockPort + Send + Sync> =
            Arc::new(crate::test_support::StepClock::new(1_000));
        let mut discovery = MdnsDiscovery::new(clock);
        discovery.own_id = "own-0000".to_string();
        let entries = discovery.entries.clone();
        let ignored = discovery.ignored.clone();
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = entries.lock().unwrap();
            panic!("poison cache");
        }));
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = ignored.lock().unwrap();
            panic!("poison ignored");
        }));
        remember(&discovery.entries, "fullname", advert());
        forget(&discovery.entries, "fullname");
        remember_ignored(
            &discovery.ignored,
            "fullname",
            AdvertIgnoreReason::NoAddress,
            1_000,
        );
        forget_ignored(&discovery.ignored, "fullname");
        assert!(discovery.peers().is_empty());
        assert!(discovery.ignored_adverts().is_empty());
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

    /// CLU-01, issue 514: `mdns-sd` delivers `ServiceResolved` only when a
    /// record is first accepted into its cache; a live record then goes long
    /// stretches (the operator's network: 54 s between two resolved events)
    /// without a new one. The peer stays listed for as long as its record is
    /// fresh — the entry has no age of its own.
    #[test]
    fn clu_01_a_live_peer_stays_listed_across_a_long_resolved_event_gap() {
        let clock = Arc::new(crate::test_support::StepClock::new(1_000));
        let mut discovery = MdnsDiscovery::new(clock.clone());
        discovery.own_id = "own-0000".to_string();
        remember(
            &discovery.entries,
            "sb-own-0000._statsbiker._tcp.local.",
            advert_with_id("own-0000"),
        );
        remember(
            &discovery.entries,
            "sb-8f3c._statsbiker._tcp.local.",
            advert(),
        );
        let peers = discovery.peers();
        assert_eq!(peers.len(), 1, "the own advert never appears as a peer");
        assert_eq!(peers[0].id, advert().id);
        // 54 s: the gap between the browse re-query at 16 s and the next
        // resolved event at 63 s — the old 3 s age-out dropped the peer here.
        clock.advance(54_000);
        assert_eq!(discovery.peers().len(), 1, "the record is still fresh");
        // No service-removed and no verify failure: the entry never ages out.
        clock.advance(600_000);
        assert_eq!(discovery.peers().len(), 1);
    }

    /// CLU-01, issue 514: the freshness tick asks `mdns-sd` to verify each
    /// cached peer's records once a second; the record's own expiry is what
    /// ends the listing (`ServiceRemoved` → `forget`).
    #[test]
    fn clu_01_the_verify_tick_runs_once_a_second_and_a_removed_record_leaves_at_once() {
        let clock = Arc::new(crate::test_support::StepClock::new(1_000));
        let mut discovery = MdnsDiscovery::new(clock.clone());
        discovery.own_id = "own-0000".to_string();
        remember(
            &discovery.entries,
            "sb-8f3c._statsbiker._tcp.local.",
            advert(),
        );
        let fullname = "sb-8f3c._statsbiker._tcp.local.".to_string();
        // Right after the resolved event the tick verifies at once.
        assert_eq!(
            due_verifications(&discovery.entries, clock.epoch_millis() as i64),
            vec![fullname.clone()]
        );
        // The 200 ms receiver poll repeats inside the tick window: no verify.
        clock.advance(200);
        assert!(due_verifications(&discovery.entries, clock.epoch_millis() as i64).is_empty());
        clock.advance(799);
        assert!(due_verifications(&discovery.entries, clock.epoch_millis() as i64).is_empty());
        clock.advance(1);
        assert_eq!(
            due_verifications(&discovery.entries, clock.epoch_millis() as i64),
            vec![fullname.clone()],
            "the next verify falls one RECORD_VERIFY_INTERVAL_MS later"
        );
        // mdns-sd flushed the record after the verify deadline passed without
        // an answer and reported ServiceRemoved: the peer leaves within 3 s.
        forget(&discovery.entries, &fullname);
        assert!(discovery.peers().is_empty());
        assert!(due_verifications(&discovery.entries, clock.epoch_millis() as i64).is_empty());
    }

    #[test]
    fn the_cache_remembers_by_id_and_forgets_by_fullname() {
        let entries: Arc<Mutex<Vec<DiscoveredEntry>>> = Arc::new(Mutex::new(Vec::new()));
        let mut peer = advert();
        peer.addresses = vec!["192.168.0.10".to_string()];
        remember(&entries, "sb-8f3c._statsbiker._tcp.local.", peer.clone());
        let before = entries.lock().unwrap()[0].last_verify_ms;
        let mut refreshed = peer;
        refreshed.name = "LP-XPS 15 (renamed)".to_string();
        // A second resolved event updates the advert and re-arms the tick.
        let marked = {
            let mut guard = entries.lock().unwrap();
            guard[0].last_verify_ms = Some(1_500);
            guard[0].advert.name != refreshed.name
        };
        assert!(before.is_none());
        assert!(marked);
        remember(
            &entries,
            "sb-8f3c._statsbiker._tcp.local.",
            refreshed.clone(),
        );
        assert_eq!(entries.lock().unwrap().len(), 1);
        assert_eq!(entries.lock().unwrap()[0].advert.name, refreshed.name);
        assert!(entries.lock().unwrap()[0].last_verify_ms.is_none());
        forget(&entries, "sb-8f3c._statsbiker._tcp.local.");
        assert!(entries.lock().unwrap().is_empty());
    }

    /// CLU-01, issue 514: dropped adverts are never silent — the reason is
    /// kept for the diagnostics report (newest first, bounded, one row per
    /// fullname) and cleared when the advert resolves as a device.
    #[test]
    fn clu_01_a_dropped_advert_keeps_its_reason_until_it_resolves() {
        let clock: Arc<dyn ClockPort + Send + Sync> =
            Arc::new(crate::test_support::StepClock::new(1_000));
        let discovery = MdnsDiscovery::new(clock);
        remember_ignored(
            &discovery.ignored,
            "sb-bad1._statsbiker._tcp.local.",
            AdvertIgnoreReason::MissingId,
            1_000,
        );
        remember_ignored(
            &discovery.ignored,
            "sb-bad2._statsbiker._tcp.local.",
            AdvertIgnoreReason::NoAddress,
            1_100,
        );
        // The same advert seen again with another reason keeps one row.
        remember_ignored(
            &discovery.ignored,
            "sb-bad1._statsbiker._tcp.local.",
            AdvertIgnoreReason::UnknownPlatform,
            1_200,
        );
        let ignored = discovery.ignored_adverts();
        assert_eq!(ignored.len(), 2);
        assert_eq!(ignored[0].fullname, "sb-bad1._statsbiker._tcp.local.");
        assert_eq!(ignored[0].reason, AdvertIgnoreReason::UnknownPlatform);
        assert_eq!(ignored[0].seen_at_ms, 1_200);
        assert_eq!(ignored[1].reason, AdvertIgnoreReason::NoAddress);
        // One slot per fullname, newest first, capped at IGNORED_LIMIT.
        for index in 0..20 {
            remember_ignored(
                &discovery.ignored,
                &format!("sb-out{index}._statsbiker._tcp.local."),
                AdvertIgnoreReason::InvalidData,
                index,
            );
        }
        assert_eq!(discovery.ignored_adverts().len(), IGNORED_LIMIT);
        // The advert resolves as a StatsBiker device: its row goes away.
        forget_ignored(&discovery.ignored, "sb-bad1._statsbiker._tcp.local.");
        assert!(
            discovery
                .ignored_adverts()
                .iter()
                .all(|row| row.fullname != "sb-bad1._statsbiker._tcp.local.")
        );
    }

    /// CLU-01, issue 514: the receiver turns an event into the cache change —
    /// a device advert is listed and its old ignore row cleared, an ignored
    /// advert keeps its reason, an own advert is skipped, a removal forgets
    /// the peer and asks for the browse to be re-armed.
    #[test]
    fn clu_01_a_resolved_event_lists_a_device_or_keeps_the_ignore_reason() {
        let entries: Arc<Mutex<Vec<DiscoveredEntry>>> = Arc::new(Mutex::new(Vec::new()));
        let ignored: Arc<Mutex<Vec<IgnoredAdvert>>> = Arc::new(Mutex::new(Vec::new()));
        let fullname = "sb-8f3c._statsbiker._tcp.local.";
        remember_ignored(&ignored, fullname, AdvertIgnoreReason::MissingPlatform, 900);
        let parsed = peer_from_parts(47820, vec!["192.168.0.16".to_string()], valid_lookup);
        apply_resolved(fullname, parsed, "own-0000", &entries, &ignored, 1_000);
        assert_eq!(entries.lock().unwrap().len(), 1);
        assert!(ignored.lock().unwrap().is_empty(), "the ignore row clears");

        // An advert that is not a device keeps its reason and is not listed.
        apply_resolved(
            "sb-bad1._statsbiker._tcp.local.",
            Err(AdvertIgnoreReason::NoAddress),
            "own-0000",
            &entries,
            &ignored,
            1_100,
        );
        assert_eq!(entries.lock().unwrap().len(), 1);
        {
            let rows = ignored.lock().unwrap();
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].reason, AdvertIgnoreReason::NoAddress);
        }

        // The own advert never becomes a peer and never an ignore row.
        let own = peer_from_parts(47820, vec!["192.168.0.10".to_string()], |key| {
            if key == "id" {
                Some("own-0000".to_string())
            } else {
                valid_lookup(key)
            }
        });
        apply_resolved(
            "sb-own-0000._statsbiker._tcp.local.",
            own,
            "own-0000",
            &entries,
            &ignored,
            1_200,
        );
        assert_eq!(entries.lock().unwrap().len(), 1);
        assert_eq!(ignored.lock().unwrap().len(), 1);

        // ServiceRemoved forgets the peer and asks for a re-armed browse.
        let action = apply_event(
            ServiceEvent::ServiceRemoved(
                "_statsbiker._tcp.local.".to_string(),
                fullname.to_string(),
            ),
            "own-0000",
            &entries,
            &ignored,
            1_300,
        );
        assert_eq!(action, EventAction::RearmBrowse);
        assert!(entries.lock().unwrap().is_empty());
        // Any other daemon event asks for nothing.
        let action = apply_event(
            ServiceEvent::SearchStarted("_statsbiker._tcp.local.".to_string()),
            "own-0000",
            &entries,
            &ignored,
            1_400,
        );
        assert_eq!(action, EventAction::None);
    }

    fn advert_with_id(id: &str) -> PeerAdvert {
        PeerAdvert {
            id: id.to_string(),
            ..advert()
        }
    }
}
