//! Cluster discovery behind [`ClusterDiscoveryPort`](sb_ports::ClusterDiscoveryPort)
//! (CLU-01, PLT-20, plan §5.2).
//!
//! The service type is [`CLUSTER_SERVICE_TYPE`](sb_ports::CLUSTER_SERVICE_TYPE)
//! and the TXT record carries `id`, `name`, `platform`, `proto`, `data` and
//! `transport` (all lowercase keys, UTF-8). The short id is derived from `id`
//! (`short_id(id)`), the port comes from SRV, the addresses from A/AAAA.
//!
//! # The TTL hangs on the advertised record, not on a resolved event
//!
//! `mdns-sd` emits `ServiceResolved` when a record is first accepted into its
//! cache — and not when an answer only refreshes the record's TTL — and emits
//! `ServiceRemoved` when the record expires or a goodbye arrives. Its browse
//! re-queries on a doubling schedule (1, 2, 4, 8, 16, 32, 63 s …), so a live
//! device can go a minute without a new `ServiceResolved`. An age-out from
//! the arrival of the resolved event (the old 3 s `PEER_TTL_MS` window) hid a
//! live peer between two events (issue 514).
//!
//! The desktop adapter therefore keeps a peer while its **record** is fresh:
//! every cached peer's records are re-verified on a
//! [`RECORD_VERIFY_INTERVAL_MS`] tick, `mdns-sd` queries them and the device's
//! answer refreshes the record TTL; without an answer `mdns-sd` flushes the
//! record after [`RECORD_VERIFY_TIMEOUT_MS`] and reports `ServiceRemoved`. One
//! tick plus one deadline stays inside [`PEER_TTL_MS`], so CLU-01's
//! appear/leave-within-3-s rule still holds.
//!
//! A browsed advert that is not a StatsBiker device is never dropped
//! silently: [`parse_txt`] answers the [`AdvertIgnoreReason`] and the adapter
//! records it for the diagnostics report ([`IgnoredAdvert`]).
//!
//! Linux and the desktop build use `mdns-sd` (`discovery::linux`); the Android
//! build compiles no mDNS stack here — the platform `NsdManager` bridge lands
//! behind the same port in `sb-adapter-android` (card 4). No server, no
//! internet, no hand-written mDNS parser.

use sb_ports::{AdvertIgnoreReason, ClusterPlatform, ClusterTransportKind, PeerAdvert};

/// How long a peer may stay without a fresh mDNS answer: the appear/leave
/// budget of CLU-01 (≤ 3 s).
pub const PEER_TTL_MS: i64 = 3_000;

/// How often the desktop adapter re-verifies each cached peer's records with
/// `mdns-sd` (`ServiceDaemon::verify`): one `verify` call per tick per peer.
pub const RECORD_VERIFY_INTERVAL_MS: i64 = 1_000;

/// The deadline one `verify` call gives the announced records: an answer
/// refreshes the record TTL, no answer within this window flushes the record
/// and `mdns-sd` reports `ServiceRemoved`. A tick plus this deadline stays
/// inside [`PEER_TTL_MS`] in the worst case.
pub const RECORD_VERIFY_TIMEOUT_MS: u64 = 1_500;

/// The advertised name is cut to 40 bytes and non-ASCII is replaced
/// (plan §5.2).
pub const NAME_MAX_BYTES: usize = 40;

/// TXT key: the 32-hex device id.
pub const TXT_ID: &str = "id";
/// TXT key: the device name (max 40 bytes, ASCII).
pub const TXT_NAME: &str = "name";
/// TXT key: `laptop` | `phone`.
pub const TXT_PLATFORM: &str = "platform";
/// TXT key: the wire protocol version as a decimal string.
pub const TXT_PROTO: &str = "proto";
/// TXT key: the store schema version as a decimal string.
pub const TXT_DATA: &str = "data";
/// TXT key: the link class word (`wired` | `wifi` | `unknown`).
pub const TXT_TRANSPORT: &str = "transport";

#[cfg(not(target_os = "android"))]
pub mod linux;

#[cfg(not(target_os = "android"))]
pub use linux::MdnsDiscovery;

#[cfg(target_os = "android")]
pub mod android;

#[cfg(target_os = "android")]
pub use android::AndroidDiscovery;

/// The device name as the TXT record carries it: non-ASCII characters become
/// `_`, the result is at most 40 bytes on a character boundary and an empty
/// name becomes `StatsBiker`.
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

/// The six TXT properties of an advert (plan §5.2).
pub fn build_txt_properties(advert: &PeerAdvert) -> Vec<(String, String)> {
    vec![
        (TXT_ID.to_string(), advert.id.clone()),
        (TXT_NAME.to_string(), sanitize_name(&advert.name)),
        (TXT_PLATFORM.to_string(), advert.platform.word().to_string()),
        (TXT_PROTO.to_string(), advert.proto_version.to_string()),
        (TXT_DATA.to_string(), advert.data_version.to_string()),
        (
            TXT_TRANSPORT.to_string(),
            advert.transport.word().to_string(),
        ),
    ]
}

/// What a peer's TXT record carried, before the SRV port and the resolved
/// addresses are added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedTxt {
    pub id: String,
    pub name: String,
    pub platform: ClusterPlatform,
    pub proto_version: u16,
    pub data_version: u32,
    pub transport: ClusterTransportKind,
}

/// Decode the TXT properties into [`ParsedTxt`]. `lookup` returns the value
/// of one key. A record without `id`, a valid `platform`, a decimal `proto`
/// and a decimal `data` is not a StatsBiker device and answers the
/// [`AdvertIgnoreReason`] that names the gap — never a silent `None`. A
/// missing or unknown `transport` is `unknown` — never a guess.
pub fn parse_txt(lookup: impl Fn(&str) -> Option<String>) -> Result<ParsedTxt, AdvertIgnoreReason> {
    let id = lookup(TXT_ID)
        .map(|id| id.trim().to_string())
        .unwrap_or_default();
    if id.is_empty() {
        return Err(AdvertIgnoreReason::MissingId);
    }
    let platform_word = lookup(TXT_PLATFORM)
        .map(|word| word.trim().to_string())
        .unwrap_or_default();
    if platform_word.is_empty() {
        return Err(AdvertIgnoreReason::MissingPlatform);
    }
    let platform =
        ClusterPlatform::parse(&platform_word).ok_or(AdvertIgnoreReason::UnknownPlatform)?;
    let proto_version: u16 = lookup(TXT_PROTO)
        .and_then(|value| value.trim().parse().ok())
        .ok_or(AdvertIgnoreReason::InvalidProto)?;
    let data_version: u32 = lookup(TXT_DATA)
        .and_then(|value| value.trim().parse().ok())
        .ok_or(AdvertIgnoreReason::InvalidData)?;
    let transport = lookup(TXT_TRANSPORT)
        .and_then(|word| ClusterTransportKind::parse(word.trim()))
        .unwrap_or(ClusterTransportKind::Unknown);
    let name = lookup(TXT_NAME)
        .map(|name| sanitize_name(&name))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| format!("device {}", sb_ports::short_id(&id)));
    Ok(ParsedTxt {
        id,
        name,
        platform,
        proto_version,
        data_version,
        transport,
    })
}

/// The DNS-SD instance name of an advert: `sb-<short id>` (the readable name
/// is in the TXT record, never parsed out of the instance name).
pub fn instance_name(advert: &PeerAdvert) -> String {
    format!("sb-{}", sb_ports::short_id(&advert.id))
}

/// The advertised host name.
pub fn host_name(advert: &PeerAdvert) -> String {
    format!("{}.local.", instance_name(advert))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::short_id;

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

    #[test]
    fn the_txt_properties_round_trip_through_parse_txt() {
        let advert = advert();
        let properties = build_txt_properties(&advert);
        let keys: Vec<&str> = properties.iter().map(|(key, _)| key.as_str()).collect();
        assert_eq!(
            keys,
            vec!["id", "name", "platform", "proto", "data", "transport"]
        );
        let parsed = parse_txt(|key| {
            properties
                .iter()
                .find(|(candidate, _)| candidate == key)
                .map(|(_, value)| value.clone())
        })
        .expect("the advert parses");
        assert_eq!(parsed.id, advert.id);
        assert_eq!(parsed.name, advert.name);
        assert_eq!(parsed.platform, ClusterPlatform::Laptop);
        assert_eq!(parsed.proto_version, 1);
        assert_eq!(parsed.data_version, 35);
        assert_eq!(parsed.transport, ClusterTransportKind::Wired);
        assert_eq!(short_id(&parsed.id), "8f3c");
    }

    #[test]
    fn the_name_is_cut_to_40_ascii_bytes_and_missing_transport_is_unknown() {
        let long = PeerAdvert {
            name: "Ünïcode-Name-mit-sehr-vielen-Zeichen-über-40-Bytes".to_string(),
            ..advert()
        };
        let properties = build_txt_properties(&long);
        let name = &properties.iter().find(|(k, _)| k == "name").unwrap().1;
        assert!(name.len() <= NAME_MAX_BYTES);
        assert!(name.is_ascii(), "{name}");

        let parsed = parse_txt(|key| match key {
            "id" => Some("abcdef".to_string()),
            "name" => Some("Phone".to_string()),
            "platform" => Some("phone".to_string()),
            "proto" => Some("1".to_string()),
            "data" => Some("35".to_string()),
            _ => None,
        })
        .unwrap();
        assert_eq!(parsed.transport, ClusterTransportKind::Unknown);
        assert_eq!(short_id(&parsed.id), "cdef");
    }

    /// CLU-01, issue 514: a dropped advert names the gap that dropped it —
    /// every rejection is a reason of the diagnostics vocabulary, never a
    /// silent `None`.
    #[test]
    fn clu_01_a_dropped_advert_names_its_ignore_reason() {
        let base = |key: &str| match key {
            "id" => Some("abcdef".to_string()),
            "platform" => Some("phone".to_string()),
            "proto" => Some("1".to_string()),
            "data" => Some("35".to_string()),
            _ => None,
        };
        assert!(parse_txt(base).is_ok());
        let rejected = |lookup: &dyn Fn(&str) -> Option<String>| parse_txt(lookup).unwrap_err();
        assert_eq!(
            rejected(&|key| if key == "id" { None } else { base(key) }),
            AdvertIgnoreReason::MissingId
        );
        assert_eq!(
            rejected(&|key| if key == "id" {
                Some("  ".to_string())
            } else {
                base(key)
            }),
            AdvertIgnoreReason::MissingId,
            "an empty id is not a device either"
        );
        assert_eq!(
            rejected(&|key| if key == "platform" { None } else { base(key) }),
            AdvertIgnoreReason::MissingPlatform
        );
        assert_eq!(
            rejected(&|key| if key == "platform" {
                Some("tv".to_string())
            } else {
                base(key)
            }),
            AdvertIgnoreReason::UnknownPlatform
        );
        assert_eq!(
            rejected(&|key| if key == "proto" {
                Some("x".to_string())
            } else {
                base(key)
            }),
            AdvertIgnoreReason::InvalidProto
        );
        assert_eq!(
            rejected(&|key| if key == "proto" { None } else { base(key) }),
            AdvertIgnoreReason::InvalidProto
        );
        assert_eq!(
            rejected(&|key| if key == "data" {
                Some("x".to_string())
            } else {
                base(key)
            }),
            AdvertIgnoreReason::InvalidData
        );
        assert_eq!(
            rejected(&|key| if key == "data" { None } else { base(key) }),
            AdvertIgnoreReason::InvalidData
        );
    }

    /// CLU-01, issue 514: the freshness tick and the verify deadline stay
    /// inside the 3 s appear/leave budget — one tick (≤ 1 s) plus one deadline
    /// (1.5 s) is at most 2.5 s, and the first query of a deadline is
    /// retransmitted once inside the window.
    #[test]
    fn clu_01_the_verify_tick_and_deadline_stay_inside_the_three_second_ttl() {
        // Compile-time invariants of the freshness rule (CLU-01, issue 514):
        // the 3 s budget of the requirement, one verify tick plus one verify
        // deadline inside it, and a deadline that is longer than a tick so the
        // retransmitted query inside the window gets a second answer chance.
        const {
            assert!(PEER_TTL_MS == 3_000);
            assert!(RECORD_VERIFY_INTERVAL_MS + RECORD_VERIFY_TIMEOUT_MS as i64 <= PEER_TTL_MS);
            assert!(RECORD_VERIFY_TIMEOUT_MS >= RECORD_VERIFY_INTERVAL_MS as u64);
            assert!(RECORD_VERIFY_INTERVAL_MS > 0 && RECORD_VERIFY_TIMEOUT_MS > 0);
        }
    }
}
