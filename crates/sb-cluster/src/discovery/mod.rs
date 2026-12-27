//! Cluster discovery behind [`ClusterDiscoveryPort`](sb_ports::ClusterDiscoveryPort)
//! (CLU-01, PLT-20, plan §5.2).
//!
//! The service type is [`CLUSTER_SERVICE_TYPE`](sb_ports::CLUSTER_SERVICE_TYPE)
//! and the TXT record carries `id`, `name`, `platform`, `proto`, `data` and
//! `transport` (all lowercase keys, UTF-8). The short id is derived from `id`
//! (`short_id(id)`), the port comes from SRV, the addresses from A/AAAA.
//! Adverts older than three seconds are expired by every `peers()` read — the
//! "≤ 3 s appear / disappear" rule of CLU-01.
//!
//! Linux and the desktop build use `mdns-sd` (`discovery::linux`); the Android
//! build compiles no mDNS stack here — the platform `NsdManager` bridge lands
//! behind the same port in `sb-adapter-android` (card 4). No server, no
//! internet, no hand-written mDNS parser.

use sb_ports::{ClusterPlatform, ClusterTransportKind, PeerAdvert};

/// Adverts older than this leave the list (CLU-01: ≤ 3 s).
pub const PEER_TTL_MS: i64 = 3_000;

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
/// and a decimal `data` is not a StatsBiker device and answers `None`; a
/// missing or unknown `transport` is `unknown` — never a guess.
pub fn parse_txt(lookup: impl Fn(&str) -> Option<String>) -> Option<ParsedTxt> {
    let id = lookup(TXT_ID)?.trim().to_string();
    if id.is_empty() {
        return None;
    }
    let platform = ClusterPlatform::parse(lookup(TXT_PLATFORM)?.trim())?;
    let proto_version: u16 = lookup(TXT_PROTO)?.trim().parse().ok()?;
    let data_version: u32 = lookup(TXT_DATA)?.trim().parse().ok()?;
    let transport = lookup(TXT_TRANSPORT)
        .and_then(|word| ClusterTransportKind::parse(word.trim()))
        .unwrap_or(ClusterTransportKind::Unknown);
    let name = lookup(TXT_NAME)
        .map(|name| sanitize_name(&name))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| format!("device {}", sb_ports::short_id(&id)));
    Some(ParsedTxt {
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

    #[test]
    fn a_record_without_a_valid_platform_or_version_is_not_a_cluster_device() {
        let base = |key: &str| match key {
            "id" => Some("abcdef".to_string()),
            "platform" => Some("phone".to_string()),
            "proto" => Some("1".to_string()),
            "data" => Some("35".to_string()),
            _ => None,
        };
        assert!(parse_txt(base).is_some());
        assert!(
            parse_txt(|key| if key == "platform" {
                Some("tv".to_string())
            } else {
                base(key)
            })
            .is_none()
        );
        assert!(
            parse_txt(|key| if key == "data" {
                Some("x".to_string())
            } else {
                base(key)
            })
            .is_none()
        );
        assert!(parse_txt(|key| if key == "id" { None } else { base(key) }).is_none());
        // An empty id is not a device either.
        assert!(
            parse_txt(|key| if key == "id" {
                Some("  ".to_string())
            } else {
                base(key)
            })
            .is_none()
        );
    }
}
