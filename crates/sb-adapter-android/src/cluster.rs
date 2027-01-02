//! The Android LAN-cluster discovery behind `ClusterDiscoveryPort`
//! (Cluster-Sync-MVP, CLU-01, PLT-20, plan §5.2/§5.6).
//!
//! [`AndroidClusterDiscovery`] is the phone's discovery port: the platform
//! `NsdManager` registers the `_statsbiker._tcp.` service and browses the same
//! type, behind the Kotlin object `ClusterDiscovery` in the phone's
//! `gen/android`
//! (`app/src/main/java/de/xy8000/statsbiker/ClusterDiscovery.kt`). No mDNS
//! parser is carried in the product (PLT-20): the platform resolves the
//! service and reports the TXT attributes (`id`, `name`, `platform`, `proto`,
//! `data`, `transport`), the SRV port and the resolved host address.
//!
//! The one production bridge ([`crate::jni_bridge::JniClusterDiscovery`],
//! Android target only) calls the Kotlin object; the parsing, the TXT record
//! and the port contract are unit-tested on the host over a fake bridge. The
//! NSD callbacks — `onServiceFound`, `resolveService`, `onServiceLost` — are
//! exercised on the device only (the operator acceptance of plan §6.4).
//!
//! The Kotlin side owns the service-lost signal: Android reports a vanished
//! service with `onServiceLost` and does not repeat `onServiceFound` while a
//! service is alive, so the peer list it answers is the live list (a timer
//! from the last `onServiceFound` would expire live services). `peers()` reads
//! that live list on every call — the ≤ 3 s appear/disappear rule of CLU-01
//! holds as soon as the platform reports the change.
//!
//! NSD has no service-updated callback: a resolved record (the address list)
//! is a snapshot taken when Android answered `onServiceFound`. When the host's
//! address changes (DHCP lease, Wi-Fi reconnect) the phone kept dialling the
//! old list (issue 780). `peers()` therefore re-resolves the discovered
//! services through `ClusterBridge::refresh()` once every
//! [`NSD_RESOLVE_TTL_MS`]; the shell's 1 Hz cluster poll calls `peers()`, so a
//! changed address reaches the peer list within ≤ 3 s (2 s TTL + one resolve
//! round-trip).

use sb_ports::{
    ClockPort, ClusterDiscoveryPort, ClusterPlatform, ClusterTransportKind, PeerAdvert, PortError,
    short_id,
};

/// How long a resolved NSD record is trusted before `peers()` asks the
/// platform to resolve the discovered services again (issue 780): the shell
/// polls `peers()` at 1 Hz, so a changed host address is picked up within
/// ≤ 3 s (CLU-01).
pub const NSD_RESOLVE_TTL_MS: i64 = 2_000;

/// The maximum length of the advertised name in bytes (plan §5.2).
pub const NAME_MAX_BYTES: usize = 40;

/// The six TXT keys of the advert, in the order they are handed to the
/// platform (plan §5.2): `id`, `name`, `platform`, `proto`, `data`,
/// `transport`.
pub const TXT_KEYS: [&str; 6] = ["id", "name", "platform", "proto", "data", "transport"];

/// The `ClusterDiscovery.startService` answer when the advert is registered
/// and the browse runs (issue 459).
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub const START_OK: &str = "ok";

/// Readable text of one `ClusterDiscovery.startService` answer (issue 459).
///
/// The Kotlin object answers `ok` or `err:<step>:<code>:<detail>`: the step
/// that failed (`permission`, `context`, `nsd`, `thread`, `setAttribute`,
/// `registerService`, `discoverServices`), the `NsdManager.FAILURE_*` word or
/// the exception class, and its message — `onRegistrationFailed code <n>` for
/// an asynchronous platform refusal. A string that is not an `err:` line is a
/// bridge-level reason (no activity attached yet) and is answered unchanged.
pub fn describe_start_failure(answer: &str) -> String {
    let trimmed = answer.trim();
    let mut parts = trimmed.splitn(4, ':');
    if parts.next() != Some("err") {
        return trimmed.to_string();
    }
    let step = parts.next().unwrap_or_default().trim();
    let code = parts.next().unwrap_or_default().trim();
    let detail = parts.next().unwrap_or_default().trim();
    let reason = match (code.is_empty(), detail.is_empty()) {
        (_, true) => code.to_string(),
        (true, false) => detail.to_string(),
        (false, false) => format!("{code}: {detail}"),
    };
    match step {
        "permission" => format!("local network permission required (step permission: {reason})"),
        "discoverServices" => format!(
            "the advert registered, but the peer browse failed (step discoverServices: {reason})"
        ),
        "" => format!("the NSD start failed without a step: {reason}"),
        other => format!("step {other}: {reason}"),
    }
}

/// What the discovery port asks of the Android runtime: private to the crate,
/// so the JNI bridge (Android target) and the fake bridge (host tests)
/// implement the same calls.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub(crate) trait ClusterBridge: Send + Sync {
    /// `ClusterDiscovery.startService(instanceName, port, keys, values)`:
    /// register the advert and start browsing the same service type. `Ok(())`
    /// for the answer `ok`; `Err` carries the answer line
    /// `err:<step>:<code>:<detail>` (issue 459) or a bridge-level reason (no
    /// activity attached yet).
    fn start(&self, instance: &str, port: u16, txt: &[(String, String)]) -> Result<(), String>;

    /// `ClusterDiscovery.stopService()`: stop browsing and unregister.
    fn stop(&self);

    /// `ClusterDiscovery.refresh()`: re-resolve every discovered service so a
    /// changed address list (DHCP lease, Wi-Fi reconnect) replaces the cached
    /// snapshot (issue 780). Fire-and-forget — the resolve is asynchronous on
    /// the platform side; the next `peers_text()` carries the new list once it
    /// landed. Default no-op: fakes that do not model re-resolves stay valid.
    fn refresh(&self) {}

    /// `ClusterDiscovery.peers()`: one line per peer —
    /// `id \t name \t platform \t proto \t data \t port \t transport \t addr1,addr2`.
    fn peers_text(&self) -> String;

    /// `ClusterDiscovery.transportWord()`: the link class of this device
    /// (`wired` | `wifi` | `unknown`), `None` when the runtime cannot say.
    fn transport_word(&self) -> Option<String>;

    /// `ClusterDiscovery.deviceName()`: the device model as the initial name.
    fn device_name(&self) -> Option<String>;
}

/// The device name as the TXT record carries it: non-ASCII characters become
/// `_`, the result is at most 40 bytes and an empty name becomes `StatsBiker`
/// (the same rule as `sb-cluster`'s `sanitize_name`, plan §5.2).
pub fn sanitize_name(name: &str) -> String {
    let replaced: String = name
        .trim()
        .chars()
        .map(|ch| {
            if ch.is_ascii() && !ch.is_ascii_control() {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let mut out = String::new();
    for ch in replaced.chars() {
        if out.len() + ch.len_utf8() > NAME_MAX_BYTES {
            break;
        }
        out.push(ch);
    }
    if out.trim().is_empty() {
        "StatsBiker".to_string()
    } else {
        out
    }
}

/// The DNS-SD instance name of an advert: `sb-<short id>` — the readable name
/// travels in the TXT record, never in the instance name (plan §5.2).
pub fn instance_name(advert: &PeerAdvert) -> String {
    format!("sb-{}", short_id(&advert.id))
}

/// The six TXT properties of an advert (plan §5.2), aligned with
/// [`TXT_KEYS`].
pub fn txt_properties(advert: &PeerAdvert) -> Vec<(String, String)> {
    let values = [
        advert.id.clone(),
        sanitize_name(&advert.name),
        advert.platform.word().to_string(),
        advert.proto_version.to_string(),
        advert.data_version.to_string(),
        advert.transport.word().to_string(),
    ];
    TXT_KEYS
        .into_iter()
        .zip(values)
        .map(|(key, value)| (key.to_string(), value))
        .collect()
}

/// How many octets a dotted-quad IPv4 literal has.
const IPV4_OCTETS: usize = 4;

/// Whether `text` is a dotted-quad IPv4 literal (four decimal octets
/// 0..=255) — the address family both cluster listeners bind by default.
fn is_ipv4_literal(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == IPV4_OCTETS
        && parts.iter().all(|part| {
            !part.is_empty()
                && part.len() <= 3
                && part.chars().all(|ch| ch.is_ascii_digit())
                && part.parse::<u16>().is_ok_and(|octet| octet <= 255)
        })
}

/// Split the bridge address field into dialable addresses, IPv4 literals
/// first (issue 729): drops empty entries and scoped IPv6 literals (`fe80::…%wlan0`
/// is not an `IpAddr` the dialer can parse), dedupes keeping the first
/// position, and keeps every other literal after the IPv4 ones.
fn normalize_addresses(list: &str) -> Vec<String> {
    let mut addresses: Vec<String> = Vec::new();
    for address in list.split(',').map(str::trim) {
        if address.is_empty() || address.contains('%') {
            continue;
        }
        if !addresses.iter().any(|seen| seen == address) {
            addresses.push(address.to_string());
        }
    }
    let (ipv4, rest): (Vec<String>, Vec<String>) = addresses
        .into_iter()
        .partition(|address| is_ipv4_literal(address));
    ipv4.into_iter().chain(rest).collect()
}

/// Decode one `ClusterDiscovery.peers()` line into a [`PeerAdvert`]. A line
/// without an id, a valid platform word, a decimal proto/data or a port is
/// not a StatsBiker device and answers `None`; a missing or unknown transport
/// word is `unknown` — never a guess. The address field is a comma list,
/// normalized IPv4-first (issue 729).
pub fn parse_peer_line(line: &str) -> Option<PeerAdvert> {
    let fields: Vec<&str> = line.trim_end_matches('\r').split('\t').collect();
    if fields.len() < 7 {
        return None;
    }
    let id = fields[0].trim();
    if id.is_empty() {
        return None;
    }
    let platform = ClusterPlatform::parse(fields[2].trim())?;
    let proto_version: u16 = fields[3].trim().parse().ok()?;
    let data_version: u32 = fields[4].trim().parse().ok()?;
    let port: u16 = fields[5].trim().parse().ok()?;
    let transport =
        ClusterTransportKind::parse(fields[6].trim()).unwrap_or(ClusterTransportKind::Unknown);
    let addresses: Vec<String> = fields
        .get(7)
        .map(|list| normalize_addresses(list))
        .unwrap_or_default();
    Some(PeerAdvert {
        id: id.to_string(),
        name: sanitize_name(fields[1]),
        platform,
        proto_version,
        data_version,
        port,
        addresses,
        transport,
    })
}

/// The Android NSD discovery behind [`ClusterDiscoveryPort`] (PLT-20). The
/// shell selects it under `cfg(target_os = "android")`; the desktop build
/// uses `mdns-sd` from `sb-cluster` and no Android crate enters the laptop's
/// or the `sim` graph.
pub struct AndroidClusterDiscovery {
    bridge: Box<dyn ClusterBridge + Send + Sync>,
    clock: std::sync::Arc<dyn ClockPort + Send + Sync>,
    last_resolve_ms: std::sync::Mutex<Option<i64>>,
    started: bool,
}

impl AndroidClusterDiscovery {
    /// The production discovery: the JNI bridge into the Kotlin
    /// `ClusterDiscovery` object of the phone's `gen/android`.
    #[cfg(target_os = "android")]
    pub fn new(clock: std::sync::Arc<dyn ClockPort + Send + Sync>) -> Self {
        Self::with_bridge_parts(Box::new(crate::jni_bridge::JniClusterDiscovery), clock)
    }

    /// A discovery over a bridge double: the tests run on the host with no
    /// device and no JNI. Never wired by the shell.
    #[cfg(test)]
    fn with_bridge(
        bridge: impl ClusterBridge + 'static,
        clock: std::sync::Arc<dyn ClockPort + Send + Sync>,
    ) -> Self {
        Self::with_bridge_parts(Box::new(bridge), clock)
    }

    #[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
    fn with_bridge_parts(
        bridge: Box<dyn ClusterBridge + Send + Sync>,
        clock: std::sync::Arc<dyn ClockPort + Send + Sync>,
    ) -> Self {
        Self {
            bridge,
            clock,
            last_resolve_ms: std::sync::Mutex::new(None),
            started: false,
        }
    }

    /// Ask the platform to re-resolve the discovered services when the last
    /// resolve is [`NSD_RESOLVE_TTL_MS`] old. The first `peers()` after a
    /// start only stamps the window: the Kotlin side just resolved the
    /// services on `onServiceFound`.
    fn refresh_if_due(&self) {
        let now = self.clock.epoch_millis() as i64;
        let mut last = self
            .last_resolve_ms
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        match *last {
            None => *last = Some(now),
            Some(previous) => {
                if now.saturating_sub(previous) >= NSD_RESOLVE_TTL_MS {
                    self.bridge.refresh();
                    *last = Some(now);
                }
            }
        }
    }
}

impl ClusterDiscoveryPort for AndroidClusterDiscovery {
    fn start(&mut self, advert: PeerAdvert) -> Result<(), PortError> {
        let instance = instance_name(&advert);
        let txt = txt_properties(&advert);
        match self.bridge.start(&instance, advert.port, &txt) {
            Ok(()) => {
                self.started = true;
                *self
                    .last_resolve_ms
                    .lock()
                    .unwrap_or_else(|error| error.into_inner()) = None;
                Ok(())
            }
            Err(reason) => {
                self.started = false;
                Err(PortError::UnavailableReason(format!(
                    "Android NSD: {}",
                    describe_start_failure(&reason)
                )))
            }
        }
    }

    fn stop(&mut self) {
        if self.started {
            self.bridge.stop();
        }
        self.started = false;
        *self
            .last_resolve_ms
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = None;
    }

    fn peers(&self) -> Vec<PeerAdvert> {
        if !self.started {
            return Vec::new();
        }
        self.refresh_if_due();
        self.bridge
            .peers_text()
            .lines()
            .filter_map(parse_peer_line)
            .collect()
    }
}

/// The identity seed of the phone: `(device name, link class word)` read from
/// the same Kotlin object (`Build.MODEL`, `ConnectivityManager`). `None` when
/// the runtime cannot answer — the shell then keeps its fallbacks (`StatsBiker`
/// as the name, `unknown` as the link class; never a guess).
#[cfg(target_os = "android")]
pub fn cluster_identity_seed() -> (Option<String>, Option<String>) {
    let bridge = crate::jni_bridge::JniClusterDiscovery;
    let transport = bridge
        .transport_word()
        .map(|word| word.trim().to_string())
        .filter(|word| !word.is_empty());
    let name = bridge
        .device_name()
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty());
    (name, transport)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex, MutexGuard};

    struct FakeState {
        calls: Vec<String>,
        answer: Option<String>,
        peers: String,
        transport: Option<String>,
        device: Option<String>,
    }

    #[derive(Clone)]
    struct FakeBridge {
        state: Arc<Mutex<FakeState>>,
    }

    impl FakeBridge {
        fn accepting() -> Self {
            Self {
                state: Arc::new(Mutex::new(FakeState {
                    calls: Vec::new(),
                    answer: None,
                    peers: String::new(),
                    transport: Some("wifi".to_string()),
                    device: Some("Pixel 9".to_string()),
                })),
            }
        }

        fn refusing() -> Self {
            Self::answering(
                "err:registerService:SecurityException:Missing local network permission",
            )
        }

        /// A bridge whose `startService` answers this line instead of `ok`
        /// (issue 459: `err:<step>:<code>:<detail>`, or a bridge-level reason).
        fn answering(answer: &str) -> Self {
            let bridge = Self::accepting();
            bridge.locked().answer = Some(answer.to_string());
            bridge
        }

        fn with_peers(peers: &str) -> Self {
            let bridge = Self::accepting();
            bridge.locked().peers = peers.to_string();
            bridge
        }

        fn set_peers(&self, peers: &str) {
            self.locked().peers = peers.to_string();
        }

        fn locked(&self) -> MutexGuard<'_, FakeState> {
            self.state.lock().unwrap_or_else(|e| e.into_inner())
        }

        fn calls(&self) -> Vec<String> {
            self.locked().calls.clone()
        }
    }

    impl ClusterBridge for FakeBridge {
        fn start(&self, instance: &str, port: u16, txt: &[(String, String)]) -> Result<(), String> {
            let mut state = self.locked();
            let keys: Vec<&str> = txt.iter().map(|(key, _)| key.as_str()).collect();
            state
                .calls
                .push(format!("start({instance},{port},{keys:?})"));
            match state.answer.clone() {
                None => Ok(()),
                Some(answer) => Err(answer),
            }
        }

        fn stop(&self) {
            self.locked().calls.push("stop".to_string());
        }

        fn refresh(&self) {
            self.locked().calls.push("refresh".to_string());
        }

        fn peers_text(&self) -> String {
            self.locked().calls.push("peers".to_string());
            self.locked().peers.clone()
        }

        fn transport_word(&self) -> Option<String> {
            self.locked().transport.clone()
        }

        fn device_name(&self) -> Option<String> {
            self.locked().device.clone()
        }
    }

    /// A deterministic clock the tests advance by hand (issue 780).
    struct StepClock {
        now_ms: std::sync::atomic::AtomicU64,
    }

    impl StepClock {
        fn new(now_ms: u64) -> Self {
            Self {
                now_ms: std::sync::atomic::AtomicU64::new(now_ms),
            }
        }

        fn advance(&self, delta_ms: u64) {
            self.now_ms
                .fetch_add(delta_ms, std::sync::atomic::Ordering::SeqCst);
        }
    }

    impl ClockPort for StepClock {
        fn epoch_millis(&self) -> u64 {
            self.now_ms.load(std::sync::atomic::Ordering::SeqCst)
        }

        fn monotonic_millis(&self) -> u64 {
            self.epoch_millis()
        }
    }

    fn test_clock() -> std::sync::Arc<dyn ClockPort + Send + Sync> {
        std::sync::Arc::new(StepClock::new(1_000))
    }

    fn advert() -> PeerAdvert {
        PeerAdvert {
            id: "9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3c".to_string(),
            name: "LP-XPS 15".to_string(),
            platform: ClusterPlatform::Laptop,
            proto_version: 1,
            data_version: 35,
            port: 47820,
            addresses: vec!["192.168.0.10".to_string()],
            transport: ClusterTransportKind::Wired,
        }
    }

    fn peer_line() -> String {
        "a41f2a3b4c5d6e7f8091a2b3c4d5e9a41\tPixel 8\tphone\t1\t35\t47820\twifi\t192.168.0.20\n"
            .to_string()
    }

    /// The shell shares the discovery behind `Box<dyn ClusterDiscoveryPort +
    /// Send>`, so the adapter type must be `Send`; this fails to compile
    /// otherwise.
    #[test]
    fn the_discovery_adapter_is_send_for_the_cluster_service() {
        fn assert_send<T: Send + 'static>() {}
        assert_send::<AndroidClusterDiscovery>();
    }

    #[test]
    fn start_advertises_the_six_txt_keys_and_peers_parses_the_bridge_answer() {
        let bridge = FakeBridge::with_peers(&peer_line());
        let mut discovery = AndroidClusterDiscovery::with_bridge(bridge.clone(), test_clock());
        assert!(
            discovery.peers().is_empty(),
            "a stopped discovery lists nothing"
        );

        discovery.start(advert()).expect("the fake NSD accepts");
        assert_eq!(
            bridge.calls(),
            [
                "start(sb-8f3c,47820,[\"id\", \"name\", \"platform\", \"proto\", \"data\", \"transport\"])"
            ]
        );
        let peers = discovery.peers();
        assert_eq!(peers.len(), 1);
        let peer = &peers[0];
        assert_eq!(peer.id, "a41f2a3b4c5d6e7f8091a2b3c4d5e9a41");
        assert_eq!(peer.name, "Pixel 8");
        assert_eq!(peer.platform, ClusterPlatform::Phone);
        assert_eq!(peer.transport, ClusterTransportKind::Wifi);
        assert_eq!(peer.port, 47820);
        assert_eq!(peer.addresses, vec!["192.168.0.20".to_string()]);

        discovery.stop();
        assert_eq!(bridge.calls().last().map(String::as_str), Some("stop"));
        discovery.stop();
        assert_eq!(
            bridge.calls().iter().filter(|call| *call == "stop").count(),
            1,
            "a second stop reaches nothing: the discovery is already stopped"
        );
        assert!(discovery.peers().is_empty());
    }

    #[test]
    fn parse_peer_line_orders_ipv4_first_and_drops_scoped_literals() {
        let line = "a41f2a3b4c5d6e7f8091a2b3c4d5e9a41\tPixel 8\tphone\t1\t35\t47820\twifi\tfe80::1%wlan0,192.168.0.10,10.0.0.5\n";
        let peer = parse_peer_line(line).expect("the line is a StatsBiker peer");
        assert_eq!(
            peer.addresses,
            vec!["192.168.0.10".to_string(), "10.0.0.5".to_string()],
            "the scoped link-local literal is dropped, IPv4 order is kept"
        );
    }

    #[test]
    fn parse_peer_line_keeps_ipv6_after_ipv4_and_dedupes() {
        let line = "a41f2a3b4c5d6e7f8091a2b3c4d5e9a41\tPixel 8\tphone\t1\t35\t47820\twifi\t2001:db8::5,192.168.0.10,2001:db8::5\n";
        let peer = parse_peer_line(line).expect("the line is a StatsBiker peer");
        assert_eq!(
            peer.addresses,
            vec!["192.168.0.10".to_string(), "2001:db8::5".to_string()]
        );
    }

    #[test]
    fn parse_peer_line_keeps_an_empty_address_field_empty() {
        let line = "a41f2a3b4c5d6e7f8091a2b3c4d5e9a41\tPixel 8\tphone\t1\t35\t47820\twifi\t\n";
        let peer = parse_peer_line(line).expect("the line is a StatsBiker peer");
        assert!(peer.addresses.is_empty());
    }

    fn unavailable_reason(error: PortError) -> String {
        match error {
            PortError::UnavailableReason(reason) => reason,
            other => panic!("expected UnavailableReason, got {other:?}"),
        }
    }

    #[test]
    fn a_refused_start_is_unavailable_and_never_a_silent_success() {
        let bridge = FakeBridge::refusing();
        let mut discovery = AndroidClusterDiscovery::with_bridge(bridge.clone(), test_clock());
        let reason = unavailable_reason(discovery.start(advert()).unwrap_err());
        assert_eq!(
            reason,
            "Android NSD: step registerService: SecurityException: Missing local network permission"
        );
        assert!(discovery.peers().is_empty());
        discovery.stop();
        assert_eq!(
            bridge.calls(),
            [
                "start(sb-8f3c,47820,[\"id\", \"name\", \"platform\", \"proto\", \"data\", \"transport\"])"
            ]
        );
    }

    #[test]
    fn an_async_registration_refusal_carries_the_step_and_the_nsd_error_code() {
        let bridge = FakeBridge::answering(
            "err:registerService:FAILURE_ALREADY_ACTIVE:onRegistrationFailed code 3",
        );
        let mut discovery = AndroidClusterDiscovery::with_bridge(bridge, test_clock());
        let reason = unavailable_reason(discovery.start(advert()).unwrap_err());
        assert_eq!(
            reason,
            "Android NSD: step registerService: FAILURE_ALREADY_ACTIVE: onRegistrationFailed code 3"
        );
    }

    #[test]
    fn a_discovery_failure_after_the_registration_never_reads_as_a_registration_refusal() {
        let bridge = FakeBridge::answering(
            "err:discoverServices:FAILURE_INTERNAL_ERROR:onStartDiscoveryFailed code 0",
        );
        let mut discovery = AndroidClusterDiscovery::with_bridge(bridge.clone(), test_clock());
        let reason = unavailable_reason(discovery.start(advert()).unwrap_err());
        assert_eq!(
            reason,
            "Android NSD: the advert registered, but the peer browse failed (step \
             discoverServices: FAILURE_INTERNAL_ERROR: onStartDiscoveryFailed code 0)"
        );
        assert!(
            !reason.contains("refused"),
            "the advert was registered: {reason}"
        );
        assert!(
            discovery.peers().is_empty(),
            "a failed start is no running discovery"
        );
    }

    #[test]
    fn a_missing_local_network_permission_is_named_and_never_a_registration_refusal() {
        let bridge = FakeBridge::answering(
            "err:permission:denied:android.permission.ACCESS_LOCAL_NETWORK is not granted",
        );
        let mut discovery = AndroidClusterDiscovery::with_bridge(bridge, test_clock());
        let reason = unavailable_reason(discovery.start(advert()).unwrap_err());
        assert_eq!(
            reason,
            "Android NSD: local network permission required (step permission: denied: \
             android.permission.ACCESS_LOCAL_NETWORK is not granted)"
        );
        assert!(!reason.contains("refused"), "{reason}");
    }

    #[test]
    fn a_bridge_level_reason_is_answered_unchanged_and_no_step_is_invented() {
        let bridge =
            FakeBridge::answering("the Android NSD bridge is not attached to an activity yet");
        let mut discovery = AndroidClusterDiscovery::with_bridge(bridge, test_clock());
        let reason = unavailable_reason(discovery.start(advert()).unwrap_err());
        assert_eq!(
            reason,
            "Android NSD: the Android NSD bridge is not attached to an activity yet"
        );
    }

    #[test]
    fn describe_start_failure_reads_every_step_and_code_shape() {
        assert_eq!(
            describe_start_failure("err:thread:main:startService must not run on the main thread"),
            "step thread: main: startService must not run on the main thread"
        );
        assert_eq!(
            describe_start_failure("err:registerService:timeout:no answer within 5000 ms"),
            "step registerService: timeout: no answer within 5000 ms"
        );
        assert_eq!(
            describe_start_failure("err:setAttribute:RuntimeException:value too long"),
            "step setAttribute: RuntimeException: value too long"
        );
        assert_eq!(
            describe_start_failure("err:discoverServices:IllegalStateException:listener: in use"),
            "the advert registered, but the peer browse failed (step discoverServices: \
             IllegalStateException: listener: in use)"
        );
        assert_eq!(
            describe_start_failure("err:nsd:missing"),
            "step nsd: missing"
        );
        assert_eq!(
            describe_start_failure("err::only a detail"),
            "the NSD start failed without a step: only a detail"
        );
        assert_eq!(describe_start_failure("  ok  "), "ok");
        assert_eq!(START_OK, "ok");
    }

    #[test]
    fn the_txt_properties_carry_the_sanitized_name_and_the_contract_words() {
        let properties = txt_properties(&advert());
        let keys: Vec<&str> = properties.iter().map(|(key, _)| key.as_str()).collect();
        assert_eq!(keys, TXT_KEYS);
        let value = |key: &str| {
            properties
                .iter()
                .find(|(candidate, _)| candidate == key)
                .map(|(_, value)| value.clone())
                .unwrap()
        };
        assert_eq!(value("name"), "LP-XPS 15");
        assert_eq!(value("platform"), "laptop");
        assert_eq!(value("proto"), "1");
        assert_eq!(value("data"), "35");
        assert_eq!(value("transport"), "wired");
    }

    #[test]
    fn a_long_or_non_ascii_name_is_cut_to_40_ascii_bytes_and_an_empty_one_is_statsbiker() {
        let long = "Ünïcode-Name-mit-sehr-vielen-Zeichen-über-40-Bytes";
        let sanitized = sanitize_name(long);
        assert!(sanitized.len() <= NAME_MAX_BYTES, "{sanitized}");
        assert!(sanitized.is_ascii(), "{sanitized}");
        assert_eq!(sanitize_name("   "), "StatsBiker");
        assert_eq!(sanitize_name("Phone\twith\ttabs"), "Phone_with_tabs");
    }

    #[test]
    fn a_malformed_peer_line_is_skipped_and_an_unknown_transport_word_is_unknown() {
        assert!(parse_peer_line("").is_none());
        assert!(parse_peer_line("only\tfive\tfields").is_none());
        assert!(parse_peer_line("\tname\tphone\t1\t35\t47820\twifi\t").is_none());
        assert!(parse_peer_line("id\tname\ttv\t1\t35\t47820\twifi\t").is_none());
        assert!(parse_peer_line("id\tname\tphone\tx\t35\t47820\twifi\t").is_none());
        assert!(parse_peer_line("id\tname\tphone\t1\t35\tnope\twifi\t").is_none());
        let peer = parse_peer_line("id\tname\tphone\t1\t35\t47820\t5g").unwrap();
        assert_eq!(peer.transport, ClusterTransportKind::Unknown);
        assert!(peer.addresses.is_empty(), "no address field, no address");
        let peer =
            parse_peer_line("id\tname\tlaptop\t1\t35\t47820\twired\t192.168.0.5, 192.168.0.6")
                .unwrap();
        assert_eq!(
            peer.addresses,
            vec!["192.168.0.5".to_string(), "192.168.0.6".to_string()]
        );
    }

    #[test]
    fn the_fake_bridge_answers_the_identity_seed_inputs() {
        let bridge = FakeBridge::accepting();
        assert_eq!(bridge.transport_word().as_deref(), Some("wifi"));
        assert_eq!(bridge.device_name().as_deref(), Some("Pixel 9"));
        let empty = FakeBridge::refusing();
        assert_eq!(empty.device_name().as_deref(), Some("Pixel 9"));
    }

    #[test]
    fn polling_peers_calls_refresh_only_every_two_second_ttl() {
        let bridge = FakeBridge::with_peers(&peer_line());
        let clock = std::sync::Arc::new(StepClock::new(1_000));
        let mut discovery = AndroidClusterDiscovery::with_bridge(bridge.clone(), clock.clone());
        discovery.start(advert()).expect("the fake NSD accepts");
        for _ in 0..6 {
            discovery.peers();
            clock.advance(1_000);
        }
        let refreshes = bridge
            .calls()
            .iter()
            .filter(|call| call.as_str() == "refresh")
            .count();
        assert_eq!(
            refreshes,
            2,
            "1 Hz polling over 6 s refreshes at 2 s and 4 s only: {:?}",
            bridge.calls()
        );
    }

    #[test]
    fn peers_before_start_is_empty_and_never_refreshes() {
        let bridge = FakeBridge::with_peers(&peer_line());
        let clock = std::sync::Arc::new(StepClock::new(1_000));
        let mut discovery = AndroidClusterDiscovery::with_bridge(bridge.clone(), clock.clone());
        for _ in 0..4 {
            assert!(discovery.peers().is_empty());
            clock.advance(1_000);
        }
        assert!(
            !bridge.calls().iter().any(|call| call == "refresh"),
            "a discovery that was never started asks nothing: {:?}",
            bridge.calls()
        );
        discovery.start(advert()).expect("the fake NSD accepts");
        discovery.stop();
        clock.advance(3_000);
        assert!(discovery.peers().is_empty());
        assert!(!bridge.calls().iter().any(|call| call == "refresh"));
    }

    #[test]
    fn a_refresh_replaces_the_stale_address_list() {
        let bridge = FakeBridge::with_peers(
            "a41f2a3b4c5d6e7f8091a2b3c4d5e9a41\tPixel 8\tphone\t1\t35\t47820\twifi\t192.168.0.99\n",
        );
        let clock = std::sync::Arc::new(StepClock::new(1_000));
        let mut discovery = AndroidClusterDiscovery::with_bridge(bridge.clone(), clock.clone());
        discovery.start(advert()).expect("the fake NSD accepts");
        assert_eq!(
            discovery.peers()[0].addresses,
            vec!["192.168.0.99".to_string()]
        );
        bridge.set_peers(
            "a41f2a3b4c5d6e7f8091a2b3c4d5e9a41\tPixel 8\tphone\t1\t35\t47820\twifi\t192.168.0.36\n",
        );
        clock.advance(2_000);
        assert_eq!(
            discovery.peers()[0].addresses,
            vec!["192.168.0.36".to_string()],
            "the re-resolved address replaces the stale snapshot"
        );
        assert!(bridge.calls().iter().any(|call| call == "refresh"));
    }
}
