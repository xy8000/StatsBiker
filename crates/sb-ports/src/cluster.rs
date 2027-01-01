//! The cluster ports (Cluster-Sync-MVP, CLU-01, CLU-02, CLU-22, PLT-08,
//! PLT-13, PLT-20, PLT-07).
//!
//! `docs/planning/cluster-mvp-plan.md` §5.1 fixes these names. A port is a
//! trait plus the plain types it speaks: synchronous, no `serde`, no async, no
//! socket — the runtime, TLS, mDNS and the wire format live in `sb-cluster`
//! (and on Android in `sb-adapter-android` behind the same traits). The use
//! cases in `sb-app` and the commands in `sb-shell-core` see only these
//! traits, which is what lets the whole device management run against a fake
//! without a network.
//!
//! What the MVP does not carry: no replication, no session, no ride or
//! settings record crosses the trust channel (CLU-22, PLT-08). The channel is
//! the trust handshake and a keepalive; unpairing stops the connection and is
//! never a remote wipe — the other device keeps its own store.

use crate::clock::ClockPort;
use crate::cluster_replication::PeerReplicationState;
use crate::cluster_session::{
    ClusterSessionState, ProxiedReading, PublishedPeripheral, SessionCommand, SessionCommandAck,
};
use crate::error::PortError;
use sb_domain::cluster_session::{LinkTransport, WindowStats};
use sb_domain::cluster_status::ClusterStatus;

/// The DNS-SD service type both sides advertise and browse (plan §5.2).
pub const CLUSTER_SERVICE_TYPE: &str = "_statsbiker._tcp.local.";

/// The TCP port the listener binds first; a busy port falls back to an
/// OS-assigned one, and the SRV record of the advert always carries the real
/// port (plan §5.2).
pub const CLUSTER_PREFERRED_PORT: u16 = 47820;

/// The wire protocol version (`Hello.proto`, plan §5.3, replication plan
/// §4.4, session plan §4.2): 2 adds the five `Rep*` frames of the replication;
/// 3 adds the joiner's `PairAck` (CLU-02, issue 544): the admitting side keeps
/// its trust row only after the joiner acknowledged the confirmation, and the
/// joiner keeps its own row only after the admitting side answered `Accepted`;
/// 4 adds the two session frames of the Cluster-Session slice (`SessHello`,
/// `SessMsg`, session sub-version `SESSION_PROTO`) on an accepted channel. A
/// peer on another version is refused with `protocol version` before anything
/// is read or written (PLT-13).
pub const CLUSTER_PROTOCOL_VERSION: u16 = 4;

/// The OS-keystore reference of the device's private key (`SecretPort`,
/// plan §5.4). The key is never in the database, a dump or a log.
pub const CLUSTER_IDENTITY_KEY_REF: &str = "cluster-identity-key";

/// A pairing code is six ASCII digits (CLU-02).
pub const PAIRING_CODE_LEN: usize = 6;

/// How long a pairing session's code window lasts from `start_pairing`
/// (CLU-02: 120 s valid).
pub const PAIRING_CODE_VALID_MS: i64 = 120_000;

/// How often the discovery look is refreshed while the cluster service runs:
/// the scan is always on (issue 509; operator: "use a background interval 5
/// Seconds or so to refresh here"). `ClusterServicePort::refresh_discovery`
/// renews the look once it is older than this interval, so the contract reads
/// `scanning` for the whole lifetime of the service.
pub const DISCOVERY_REFRESH_INTERVAL_MS: i64 = 5_000;

/// CLU-01 (issue 633): connected → lost only after 5 s without an answered
/// keepalive. The rule lives in `sb_domain::cluster_link`; this is the
/// contract constant beside the other cluster constants.
pub use sb_domain::cluster_link::LINK_LOST_SILENCE_MS;

/// The discovery state word of the cluster contract (`discovery`): `scanning`
/// while the discovery look is younger than
/// [`DISCOVERY_REFRESH_INTERVAL_MS`] (the always-on scan renews it on that
/// interval), `settled` only when a read finds the look older than that (the
/// look is not being refreshed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClusterDiscoveryState {
    Scanning,
    Settled,
}

impl ClusterDiscoveryState {
    /// The contract word, lowercase.
    pub fn word(self) -> &'static str {
        match self {
            Self::Scanning => "scanning",
            Self::Settled => "settled",
        }
    }

    /// Parse the contract word; an unknown word is `None` (no fallback).
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "scanning" => Some(Self::Scanning),
            "settled" => Some(Self::Settled),
            _ => None,
        }
    }
}

/// The cluster event log (issue 639, PLT-20, CLU-01): the in-memory ring cap
/// of the cluster service — the newest 256 events are kept, the oldest drop
/// off. Nothing is persisted and nothing is uploaded.
///
/// Issue 670: a consecutive repeat of the identical event (same kind, device,
/// state and reason) collapses into the newest one instead of taking a second
/// slot, so a repeating transition cycle cannot bury the newest cause under
/// copies of itself. The ring itself stays at 256.
pub const CLUSTER_LOG_LIMIT: usize = 256;

/// The newest entries the diagnostics DTO carries (issue 639): the read-only
/// view prints these 50 newest-first and names the total when it is larger.
pub const CLUSTER_LOG_VIEW_LIMIT: usize = 50;

/// CLU-16 (issue 734): the owner's shell performs one accepted routed command.
/// The lane calls `command` once the door verdict and the permit fence are
/// settled; the shell writes its trainer and reports the outcome through
/// `ClusterServicePort::complete_command`.
pub trait ClusterCommandSink: Send + Sync {
    /// Write `command` on this member's own trainer under the permit `fence`;
    /// the outcome is reported through
    /// [`ClusterServicePort::complete_command`].
    fn command(&self, command: &SessionCommand, fence: u64);
}

/// The closed event vocabulary of the cluster log (issue 639, PLT-20,
/// CLU-01, CLU-23; issue 670 adds the dial and session events): the named
/// event kinds the Diagnostics cluster log prints. No frame kind words here —
/// the frame log stays in the core.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClusterLogKind {
    /// A debounced link became present (first keepalive after silence or a
    /// freshly installed trust link); the entry carries the origin word
    /// (`paired` | `dial` | `inbound`, issue 670).
    LinkRestored,
    /// The 5 s presence rule lost the link (CLU-01); the entry carries the
    /// cause word (issue 670): `peer closed` | `read error` | `frame error` |
    /// `write error` | `keepalive silence` | `refused: <refusal word>` |
    /// `disconnect` | `replaced`, plus issue 738's `, last seen <age> ago`
    /// tail while the peer was seen in this process.
    LinkLost,
    /// A pairing attempt succeeded on this device.
    Paired,
    /// A pairing attempt was refused or failed; the entry carries the reason
    /// word.
    PairingRefused,
    /// The device left the trust list (`cluster_unpair`); the entry keeps the
    /// name it had while paired.
    Unpaired,
    /// The per-peer cluster-state word changed (`synced` | `syncing` |
    /// `degraded` | `error`, CLU-23); the entry carries the new word.
    SyncState,
    /// A dial to a paired peer did not install a link (issue 670); the entry
    /// carries the failure word: `not nearby` | `unreachable` | `tls error` |
    /// `hello failed` | `no reply` | `unexpected frame` |
    /// `refused: <refusal word>`, plus issue 738's `, attempt <n>` tail.
    DialFailed,
    /// This member formed the session group (issue 670, the creator
    /// initialised the raft group).
    SessionFormed,
    /// This member learned of a smaller peer and adopted its session id
    /// instead of forming its own (issue 670).
    SessionAdopted,
    /// The session's fence holder (Main) changed (issue 670); the entry names
    /// the new Main and carries the basis word (`weight_election` |
    /// `owner_loss_fallback`).
    LeaderChanged,
    /// A peer's session join was refused (issue 670); the entry carries the
    /// refusal word (`protocol version` — the session sub-version differed).
    JoinRefused,
    /// The session lane of this member died and was restarted (issue 676);
    /// the entry names this device and carries the fault word: `panic` (the
    /// lane thread panicked), `core` (the openraft core task of the lane
    /// stopped under it) or `start` (the lane's runtime or its openraft node
    /// could not be started). While the lane is down the derived session
    /// state reads unavailable, and the lane comes back without an app
    /// restart.
    SessionFault,
    /// A pairing window opened on this device (`start_pairing`, issue 738);
    /// the entry names this device.
    PairingStarted,
    /// A pairing code attempt was rejected (issue 738); the entry names the
    /// peer and carries the reason `wrong code, <n> attempts left`.
    PairingCodeRejected,
    /// The quorum of the session was held or lost (issue 738); the entry
    /// names this device, carries the state word `held` | `lost` and the
    /// reason `members <n> of <q>`.
    SessionQuorum,
    /// A member joined or left the live session membership (issue 738); the
    /// entry names the member, carries the state word `joined` | `left` and
    /// the reason `role <role word>`.
    SessionMember,
    /// One permit operation of this device answered (issue 738); the entry
    /// names this device, carries the state word `granted` | `renewed` |
    /// `refused` | `failed` | `released` and the reason
    /// `<peripheral>, <detail>` (`fence <n>` | `no quorum` | `not permitted`
    /// | `no permit` | `not committed`).
    SessionPermit,
    /// A member proposed a desired value (`scale` | `watts` | `gear`); the
    /// entry carries the writing member, the key as state and
    /// `base=<b> delta=<±d> value=<v>` as reason (issue 734).
    DesiredProposed,
    /// The ride host applied a changed desired value: state is the key, the
    /// reason `value=<v> delta=<±d>` (issue 734).
    DesiredApplied,
    /// The ride host refused a desired value: state is the key, the reason
    /// `value=<v> reason=<cause>` (issue 734).
    DesiredRefused,
    /// A controller routed a command to the owner: state `set_target`, reason
    /// `value=<w> fence=<n> cmd=<id>` (issue 734).
    CommandSent,
    /// The owner acknowledged a routed command as `Allowed`: state
    /// `set_target`, reason `fence=<n> cmd=<id> ms=<rtt>` (issue 734).
    CommandAcked,
    /// A routed command was refused or timed out: state `set_target`, reason
    /// `verdict=<word> cmd=<id>` (issue 734).
    CommandRefused,
    /// The owner wrote a routed command on its trainer: state `set_target`,
    /// reason `value=<w> fence=<n> cmd=<id>` (issue 734).
    CommandWritten,
}

impl ClusterLogKind {
    /// The contract word (`linkRestored`, `linkLost`, `paired`,
    /// `pairingRefused`, `unpaired`, `syncState`, `dialFailed`,
    /// `sessionFormed`, `sessionAdopted`, `leaderChanged`, `joinRefused`,
    /// `sessionFault`, `pairingStarted`, `pairingCodeRejected`,
    /// `sessionQuorum`, `sessionMember`, `sessionPermit`, `desiredProposed`,
    /// `desiredApplied`, `desiredRefused`, `commandSent`, `commandAcked`,
    /// `commandRefused`, `commandWritten`).
    pub fn word(self) -> &'static str {
        match self {
            ClusterLogKind::LinkRestored => "linkRestored",
            ClusterLogKind::LinkLost => "linkLost",
            ClusterLogKind::Paired => "paired",
            ClusterLogKind::PairingRefused => "pairingRefused",
            ClusterLogKind::Unpaired => "unpaired",
            ClusterLogKind::SyncState => "syncState",
            ClusterLogKind::DialFailed => "dialFailed",
            ClusterLogKind::SessionFormed => "sessionFormed",
            ClusterLogKind::SessionAdopted => "sessionAdopted",
            ClusterLogKind::LeaderChanged => "leaderChanged",
            ClusterLogKind::JoinRefused => "joinRefused",
            ClusterLogKind::SessionFault => "sessionFault",
            ClusterLogKind::PairingStarted => "pairingStarted",
            ClusterLogKind::PairingCodeRejected => "pairingCodeRejected",
            ClusterLogKind::SessionQuorum => "sessionQuorum",
            ClusterLogKind::SessionMember => "sessionMember",
            ClusterLogKind::SessionPermit => "sessionPermit",
            ClusterLogKind::DesiredProposed => "desiredProposed",
            ClusterLogKind::DesiredApplied => "desiredApplied",
            ClusterLogKind::DesiredRefused => "desiredRefused",
            ClusterLogKind::CommandSent => "commandSent",
            ClusterLogKind::CommandAcked => "commandAcked",
            ClusterLogKind::CommandRefused => "commandRefused",
            ClusterLogKind::CommandWritten => "commandWritten",
        }
    }

    /// Parse a contract word; an unknown word is `None`, never a fallback.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "linkRestored" => Some(ClusterLogKind::LinkRestored),
            "linkLost" => Some(ClusterLogKind::LinkLost),
            "paired" => Some(ClusterLogKind::Paired),
            "pairingRefused" => Some(ClusterLogKind::PairingRefused),
            "unpaired" => Some(ClusterLogKind::Unpaired),
            "syncState" => Some(ClusterLogKind::SyncState),
            "dialFailed" => Some(ClusterLogKind::DialFailed),
            "sessionFormed" => Some(ClusterLogKind::SessionFormed),
            "sessionAdopted" => Some(ClusterLogKind::SessionAdopted),
            "leaderChanged" => Some(ClusterLogKind::LeaderChanged),
            "joinRefused" => Some(ClusterLogKind::JoinRefused),
            "sessionFault" => Some(ClusterLogKind::SessionFault),
            "pairingStarted" => Some(ClusterLogKind::PairingStarted),
            "pairingCodeRejected" => Some(ClusterLogKind::PairingCodeRejected),
            "sessionQuorum" => Some(ClusterLogKind::SessionQuorum),
            "sessionMember" => Some(ClusterLogKind::SessionMember),
            "sessionPermit" => Some(ClusterLogKind::SessionPermit),
            "desiredProposed" => Some(ClusterLogKind::DesiredProposed),
            "desiredApplied" => Some(ClusterLogKind::DesiredApplied),
            "desiredRefused" => Some(ClusterLogKind::DesiredRefused),
            "commandSent" => Some(ClusterLogKind::CommandSent),
            "commandAcked" => Some(ClusterLogKind::CommandAcked),
            "commandRefused" => Some(ClusterLogKind::CommandRefused),
            "commandWritten" => Some(ClusterLogKind::CommandWritten),
            _ => None,
        }
    }
}

/// One timestamped cluster event of the in-memory log (issue 639, PLT-20,
/// CLU-01; issue 670 adds the cause, issue 738 the state words beside
/// `syncState` and the `<word>, <detail>` tails). `device_name` is the display
/// name captured with the entry (a removed device keeps its name); `state` is
/// the state word of the event where it carries one (the CLU-23 word of a
/// `syncState`, the quorum, membership or permit word of a session event);
/// `reason` is the cause word of the event where it applies — the link-lost
/// cause, the link-restored origin, the dial failure, the leader-change
/// basis, the refusal word of a `pairingRefused` or `joinRefused` event, the
/// sync cause with its pending count and convergence age and the permit or
/// membership detail (`None` where the kind names no cause). Local only,
/// read-only, nothing uploaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterLogEntry {
    /// The event instant, epoch milliseconds of the injected clock.
    pub at_ms: i64,
    /// The closed event kind word.
    pub kind: ClusterLogKind,
    /// The display name of the device the event is about.
    pub device_name: String,
    /// The state word of the event where it applies (issue 738); `None`
    /// otherwise.
    pub state: Option<String>,
    /// The cause word of the event where it applies; `None` otherwise.
    pub reason: Option<String>,
}

/// Direction word of one traced cluster frame (issue #766).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClusterFrameDirection {
    /// A frame this device sent.
    Tx,
    /// A frame this device received.
    Rx,
}

impl ClusterFrameDirection {
    /// The closed direction word (`tx` | `rx`).
    pub fn word(self) -> &'static str {
        match self {
            Self::Tx => "tx",
            Self::Rx => "rx",
        }
    }
}

/// One payload-free entry of the in-memory cluster frame trace (issue #766):
/// the direction word and the closed `Frame::kind()` word. The trace holds at
/// most 256 entries oldest first; replication (`Rep*`) frames are pinned — a
/// replication frame is evicted only when every slot holds one (issue 779).
/// Diagnostics export only — no DTO maps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterFrameTraceEntry {
    /// The direction the frame travelled.
    pub direction: ClusterFrameDirection,
    /// The closed frame-kind word (`Hello`, `Accepted`, …).
    pub kind: String,
}

/// The replication lane notes of one peer (issue #766): the note texts of the
/// peer's newest lane, oldest first, payload-free, at most 64. Diagnostics
/// export only — no DTO maps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterLaneNotes {
    /// The peer's device id.
    pub peer_device_id: String,
    /// The peer's display name (the device id when no name is known).
    pub peer_name: String,
    /// The lane's payload-free note texts, oldest first.
    pub notes: Vec<String>,
}

/// One linked peer's cluster link measurement for the diagnostics export only
/// (NFR-55 exception: the export file, never a DTO, a screen, a notice or a
/// cluster-log line). Filled by the session lane's per-peer `LinkMeter` at the
/// 2 s recompute: the link class, the debounced three-bar level and the raw
/// window counts, RTT percentiles, loss and reconnects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerLinkMeasurement {
    /// The peer's display name as the lane resolves it (the device id when no
    /// name is known).
    pub peer_name: String,
    /// The peer's advertised transport class (`wired` | `wifi` | `unknown`).
    pub peer_transport: ClusterTransportKind,
    /// The measured link class: `cable` only when both ends are wired.
    pub link_class: LinkTransport,
    /// The debounced three-bar link level (0–3) of the same link.
    pub link_level: u8,
    /// The raw window counts, RTT p50/p95/max, loss and reconnects.
    pub window: WindowStats,
}

/// This device's internal cluster link diagnostics for the diagnostics report
/// export only (NFR-55 exception): the own reach, its raw measurement window
/// and the per-peer link measurements. No screen DTO maps these fields, so no
/// reach number can reach an athlete surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterLinkDiagnostics {
    /// This device's id; empty when no cluster service is wired.
    pub device_id: String,
    /// This device's display name.
    pub device_name: String,
    /// This device's transport class (`wired` | `wifi` | `unknown`).
    pub transport: ClusterTransportKind,
    /// This device's own reach points (0–6).
    pub reach: u8,
    /// The raw window behind the own reach (RTT p50/p95/max, loss, counts);
    /// `None` without a session.
    pub reach_window: Option<WindowStats>,
    /// One measurement per linked peer, keyed by device id (sorted).
    pub links: std::collections::BTreeMap<String, PeerLinkMeasurement>,
}

impl Default for ClusterLinkDiagnostics {
    fn default() -> Self {
        Self {
            device_id: String::new(),
            device_name: String::new(),
            transport: ClusterTransportKind::Unknown,
            reach: 0,
            reach_window: None,
            links: std::collections::BTreeMap::new(),
        }
    }
}

/// How often the shown code rolls (CLU-02: rolls every 30 s).
pub const PAIRING_ROLL_MS: i64 = 30_000;

/// How many wrong codes invalidate the running pairing session (CLU-02).
pub const PAIRING_MAX_ATTEMPTS: u8 = 10;

/// The currently shown code plus the three previous roll codes are the four
/// valid codes of the session (120 s / 30 s, plan §5.3.5).
pub const PAIRING_VALID_ROLLS: u32 = 4;

/// One wire frame is at most 4 KiB (plan §5.3.4); a larger frame closes the
/// connection without touching the store.
pub const CLUSTER_MAX_FRAME_BYTES: usize = 4096;

/// The cluster error vocabulary of the port boundary (plan §5.1 error
/// variants): why a pairing or a connection attempt did not succeed. The
/// service's snapshot carries the same facts as state (`RefusedPeer`,
/// `pairing = None`); this enum is for a caller that needs the reason
/// directly.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ClusterError {
    /// The pairing code was presented after the 120 s window closed.
    #[error("code expired")]
    CodeExpired,
    /// The six-digit code did not match.
    #[error("wrong code")]
    WrongCode,
    /// Ten wrong codes or `cancel_pairing` invalidated the session.
    #[error("code cancelled")]
    CodeInvalidated,
    /// The peer speaks another wire protocol or store schema version.
    #[error("incompatible version: {0}")]
    IncompatibleVersion(&'static str),
    /// The peer is not in the trust list (unpaired or a pin mismatch).
    #[error("not in the trust list")]
    NotTrusted,
    /// No address of the peer accepted a connection.
    #[error("unreachable: {0}")]
    Unreachable(String),
    /// This build or platform cannot do the requested cluster step.
    #[error("unsupported: {0}")]
    Unsupported(&'static str),
}

impl From<ClusterError> for PortError {
    fn from(error: ClusterError) -> Self {
        PortError::Cluster(error.to_string())
    }
}

/// The link class of a device or a discovered peer (CLU-01). The DTO words
/// are `wired` | `wifi` | `unknown`; `unknown` is the honest answer when the
/// link class cannot be read, never a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClusterTransportKind {
    Wired,
    Wifi,
    Unknown,
}

impl ClusterTransportKind {
    /// The contract word (`wired` | `wifi` | `unknown`).
    pub fn word(self) -> &'static str {
        match self {
            ClusterTransportKind::Wired => "wired",
            ClusterTransportKind::Wifi => "wifi",
            ClusterTransportKind::Unknown => "unknown",
        }
    }

    /// Parse a contract word; an unknown word is `None`, never a fallback.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "wired" => Some(ClusterTransportKind::Wired),
            "wifi" => Some(ClusterTransportKind::Wifi),
            "unknown" => Some(ClusterTransportKind::Unknown),
            _ => None,
        }
    }
}

/// The device platform word (CLU-01: `laptop` | `phone`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClusterPlatform {
    Laptop,
    Phone,
}

impl ClusterPlatform {
    /// The contract word (`laptop` | `phone`).
    pub fn word(self) -> &'static str {
        match self {
            ClusterPlatform::Laptop => "laptop",
            ClusterPlatform::Phone => "phone",
        }
    }

    /// Parse a contract word; an unknown word is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "laptop" => Some(ClusterPlatform::Laptop),
            "phone" => Some(ClusterPlatform::Phone),
            _ => None,
        }
    }
}

/// Why a peer was refused (CLU-02, PLT-08, PLT-13). The five words are the
/// DTO words of plan §5.4/§5.5 and the CHECK of `cluster_peers.refused_reason`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RefusalReason {
    /// The peer is not in the trust list: an unpaired device, no running
    /// pairing session, or a certificate that does not match the pin.
    NotInTrustList,
    /// `Hello.proto` does not match this build's wire protocol.
    ProtocolVersion,
    /// `Hello.data` does not match this build's store schema version.
    DataVersion,
    /// The pairing code was presented after the 120 s window closed.
    CodeExpired,
    /// The pairing session was cancelled or invalidated (ten wrong codes,
    /// or `cancel_pairing`).
    CodeCancelled,
}

impl RefusalReason {
    /// Every reason, in the order the refusal words are listed.
    pub const ALL: [RefusalReason; 5] = [
        RefusalReason::NotInTrustList,
        RefusalReason::ProtocolVersion,
        RefusalReason::DataVersion,
        RefusalReason::CodeExpired,
        RefusalReason::CodeCancelled,
    ];

    /// The contract word (`not in the trust list`, `protocol version`, …).
    pub fn word(self) -> &'static str {
        match self {
            RefusalReason::NotInTrustList => "not in the trust list",
            RefusalReason::ProtocolVersion => "protocol version",
            RefusalReason::DataVersion => "data version",
            RefusalReason::CodeExpired => "code expired",
            RefusalReason::CodeCancelled => "code cancelled",
        }
    }

    /// Parse a contract word; an unknown word is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|reason| reason.word() == word)
    }
}

/// Why a pairing attempt failed without a named refusal (CLU-02, issue 542):
/// one contract word per real fail path of the pairing handshake. The word is
/// what the contract carries in `ClusterPairingOutcomeDto.reason` for a
/// `failed` outcome, so a client reads what happened instead of matching
/// message text. A cause that fits none of the words is [`Unknown`]: the
/// honest detail (e.g. the OS error) lives in the diagnostics only and never
/// enters the contract.
///
/// [`Unknown`]: PairingFailure::Unknown
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PairingFailure {
    /// The host device is not among the devices found on this network, so
    /// there was nothing to dial.
    HostNotFound,
    /// The entered code is not a six-digit code; nothing was dialed.
    InvalidCode,
    /// No connection to the host could be opened: no address, or the dial
    /// failed or timed out before TLS was up.
    Unreachable,
    /// The host took the connection but did not answer inside the handshake
    /// window.
    NoAnswer,
    /// The other device answered something that does not belong to the
    /// pairing handshake: a stray frame, an unreadable offer or message, or
    /// a confirmation that does not match the code.
    BadReply,
    /// The other device refused the attempt without one of the
    /// [`RefusalReason`] words.
    Refused,
    /// The connection broke (or the other device went away) while the
    /// handshake was running, before the answer.
    LinkDropped,
    /// A cause that fits none of the words above; the honest detail stays in
    /// the diagnostics and never enters the contract.
    Unknown,
}

impl PairingFailure {
    /// Every failure reason, in contract order; `unknown` is the last word.
    pub const ALL: [PairingFailure; 8] = [
        PairingFailure::HostNotFound,
        PairingFailure::InvalidCode,
        PairingFailure::Unreachable,
        PairingFailure::NoAnswer,
        PairingFailure::BadReply,
        PairingFailure::Refused,
        PairingFailure::LinkDropped,
        PairingFailure::Unknown,
    ];

    /// The contract word (`host not found`, `unreachable`, …, `unknown`).
    pub fn word(self) -> &'static str {
        match self {
            PairingFailure::HostNotFound => "host not found",
            PairingFailure::InvalidCode => "invalid code",
            PairingFailure::Unreachable => "unreachable",
            PairingFailure::NoAnswer => "no answer",
            PairingFailure::BadReply => "bad reply",
            PairingFailure::Refused => "refused",
            PairingFailure::LinkDropped => "link dropped",
            PairingFailure::Unknown => "unknown",
        }
    }

    /// Parse a contract word; an unknown word is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|reason| reason.word() == word)
    }
}

/// How the last pairing attempt ended (CLU-02, issue 515 and issue 542): the
/// result the contract carries so a client reads what happened instead of
/// matching error message text. The words are `paired`, `wrong code`,
/// `expired`, `cancelled`, `refused` and `failed`; a `wrong code` outcome
/// carries the remaining attempts, a `refused` outcome the [`RefusalReason`],
/// a `failed` outcome its [`PairingFailure`] reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PairingOutcome {
    /// The code matched and both devices are paired.
    Paired,
    /// The code did not match; `attempts_left` attempts remain before the
    /// session is invalidated.
    WrongCode { attempts_left: u8 },
    /// The code's 120 s window closed (`code expired`).
    Expired,
    /// The session was cancelled: `cancel_pairing` on the admitting device, or
    /// the tenth wrong code (`code cancelled`).
    Cancelled,
    /// The peer refused the attempt for a reason that is not the code itself
    /// (`not in the trust list`, `protocol version`, `data version`).
    Refused { reason: RefusalReason },
    /// The attempt could not complete; `reason` names why (CLU-02, issue 542).
    Failed { reason: PairingFailure },
}

impl PairingOutcome {
    /// The contract word of the outcome state.
    pub fn word(self) -> &'static str {
        match self {
            PairingOutcome::Paired => "paired",
            PairingOutcome::WrongCode { .. } => "wrong code",
            PairingOutcome::Expired => "expired",
            PairingOutcome::Cancelled => "cancelled",
            PairingOutcome::Refused { .. } => "refused",
            PairingOutcome::Failed { .. } => "failed",
        }
    }

    /// The remaining attempts of a `wrong code` outcome; `None` otherwise.
    pub fn attempts_left(self) -> Option<u8> {
        match self {
            PairingOutcome::WrongCode { attempts_left } => Some(attempts_left),
            _ => None,
        }
    }

    /// The refusal reason of a `refused` outcome; `None` otherwise.
    pub fn refusal_reason(self) -> Option<RefusalReason> {
        match self {
            PairingOutcome::Refused { reason } => Some(reason),
            _ => None,
        }
    }

    /// The failure reason of a `failed` outcome; `None` otherwise.
    pub fn failure_reason(self) -> Option<PairingFailure> {
        match self {
            PairingOutcome::Failed { reason } => Some(reason),
            _ => None,
        }
    }

    /// The outcome of a wire refusal: `code expired` / `code cancelled` are
    /// the explicit states, every other reason stays a `refused` outcome.
    pub fn from_refusal(reason: RefusalReason) -> Self {
        match reason {
            RefusalReason::CodeExpired => PairingOutcome::Expired,
            RefusalReason::CodeCancelled => PairingOutcome::Cancelled,
            other => PairingOutcome::Refused { reason: other },
        }
    }

    /// The outcome of a wrong code with `attempts_left` remaining: `wrong
    /// code` while attempts remain, `cancelled` at zero.
    pub fn wrong_code(attempts_left: u8) -> Self {
        if attempts_left == 0 {
            PairingOutcome::Cancelled
        } else {
            PairingOutcome::WrongCode { attempts_left }
        }
    }
}

/// This device's stable identity (CLU-01, plan §5.1). `id` is 128 bit as 32
/// lowercase hex; `short_id` is its last four hex characters (`id 8f3c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThisDevice {
    pub id: String,
    pub short_id: String,
    pub name: String,
    pub platform: ClusterPlatform,
    pub transport: ClusterTransportKind,
}

/// One discovered peer's advert: the mDNS TXT keys plus the SRV port and the
/// resolved addresses (CLU-01, plan §5.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerAdvert {
    pub id: String,
    pub name: String,
    pub platform: ClusterPlatform,
    pub proto_version: u16,
    pub data_version: u32,
    pub port: u16,
    pub addresses: Vec<String>,
    pub transport: ClusterTransportKind,
}

/// Why a browsed mDNS advert was not taken as a StatsBiker device (CLU-01,
/// issue 514): a dropped advert is reported with its reason on the
/// diagnostics report, never discarded silently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AdvertIgnoreReason {
    /// The TXT record carries no `id`, or an empty one.
    MissingId,
    /// The TXT record carries no `platform` property.
    MissingPlatform,
    /// `platform` is neither `laptop` nor `phone`.
    UnknownPlatform,
    /// The TXT record carries no decimal `proto`.
    InvalidProto,
    /// The TXT record carries no decimal `data`.
    InvalidData,
    /// The resolved advert carries no IPv4 address the cluster can dial.
    NoAddress,
}

impl AdvertIgnoreReason {
    /// Every reason, in the order the words are listed.
    pub const ALL: [AdvertIgnoreReason; 6] = [
        AdvertIgnoreReason::MissingId,
        AdvertIgnoreReason::MissingPlatform,
        AdvertIgnoreReason::UnknownPlatform,
        AdvertIgnoreReason::InvalidProto,
        AdvertIgnoreReason::InvalidData,
        AdvertIgnoreReason::NoAddress,
    ];

    /// The contract word (`missing id`, `unknown platform`, …).
    pub fn word(self) -> &'static str {
        match self {
            AdvertIgnoreReason::MissingId => "missing id",
            AdvertIgnoreReason::MissingPlatform => "missing platform",
            AdvertIgnoreReason::UnknownPlatform => "unknown platform",
            AdvertIgnoreReason::InvalidProto => "invalid proto",
            AdvertIgnoreReason::InvalidData => "invalid data",
            AdvertIgnoreReason::NoAddress => "no address",
        }
    }

    /// Parse a contract word; an unknown word is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|reason| reason.word() == word)
    }
}

/// One browsed advert the discovery adapter refused to read as a StatsBiker
/// device, with the reason and the instant it was seen (CLU-01 diagnostics,
/// issue 514).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IgnoredAdvert {
    /// The DNS-SD fullname the advert was browsed under.
    pub fullname: String,
    pub reason: AdvertIgnoreReason,
    /// The instant the advert was seen (epoch milliseconds).
    pub seen_at_ms: i64,
}

/// A peer the trust list pins (CLU-02, `cluster_peers`, state `paired`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedPeer {
    pub device_id: String,
    pub name: String,
    pub platform: ClusterPlatform,
    /// SHA-256 of the peer's certificate DER, lowercase hex.
    pub cert_fingerprint: String,
    /// The peer's self-signed device certificate (PEM).
    pub cert_pem: String,
    pub paired_at_ms: i64,
}

/// A peer that was refused, with the reason (CLU-02, `cluster_peers`,
/// state `refused`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedPeer {
    pub device_id: String,
    pub name: String,
    pub platform: ClusterPlatform,
    pub asked_at_ms: i64,
    pub reason: RefusalReason,
}

/// The running pairing session as the snapshot carries it: the code shown at
/// the read instant and the instant the session started (the 120 s window).
/// `rollsInMs` / `validForMs` are derived from [`ClockPort`] by the use case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairingCode {
    /// The six digits shown right now (raw, without the `418 907` grouping).
    pub code: String,
    /// The instant the pairing session started (`start_pairing`).
    pub issued_at_ms: i64,
}

/// The live connection state of one peer (keepalive, plan §5.3.6; CLU-01
/// issue 633): `Ping` every second, connected until [`LINK_LOST_SILENCE_MS`]
/// (5 s) without an answered keepalive, connected again on the first answered
/// keepalive. `link_level` is the three-bar level of the device row (0 = no
/// link, 1–3 = the CLU-04 thresholds on the cluster link's own measurements).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterPeerLink {
    pub device_id: String,
    /// The debounced presence (CLU-01, issue 633): a single missed keepalive
    /// window does not flip it.
    pub connected: bool,
    /// Milliseconds since the last frame of the peer; `None` when it was never
    /// seen in this process.
    pub last_seen_age_ms: Option<u64>,
    /// The debounced three-bar link level: `0` while the link is not present,
    /// `1..=3` from the cluster link's own measurements (CLU-19 amendment).
    pub link_level: u8,
}

/// The port-internal state of the cluster service (plan §5.1). The use case
/// turns it 1:1 into the `ClusterStateView` / `ClusterStateDto`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterSnapshot {
    pub this_device: ThisDevice,
    pub nearby: Vec<PeerAdvert>,
    pub paired: Vec<TrustedPeer>,
    pub refused: Vec<RefusedPeer>,
    pub links: Vec<ClusterPeerLink>,
    pub pairing: Option<PairingCode>,
    /// How the last pairing attempt ended (CLU-02, issue 515): set by the
    /// joining side after a code attempt and by the admitting side while a
    /// session runs; `None` before the first attempt and after a new session
    /// starts.
    pub pairing_outcome: Option<PairingOutcome>,
    pub protocol_version: u16,
    pub data_version: u32,
    /// One entry per paired peer: the replication status of the peer
    /// (replication plan §4.1, §4.6).
    pub replication: Vec<PeerReplicationState>,
    /// The discovery state word: `scanning` while the discovery look is
    /// younger than [`DISCOVERY_REFRESH_INTERVAL_MS`] (the always-on scan
    /// renews it on that interval), `settled` when the look has not been
    /// refreshed for an interval.
    pub discovery: ClusterDiscoveryState,
    /// The settled cluster status head of the Cluster screen (issue 668,
    /// design comment §3.1/§3.3): the precedence word of the session block and
    /// the replication aggregate, held by the service's settle latch on the
    /// 2 s recompute. Never empty; the head reads this word only.
    pub cluster_status: ClusterStatus,
    /// The session block of the snapshot (Cluster-Session plan §4.1, §4.6,
    /// CLU-03, CLU-15, CLU-19): `Some` whenever a session exists.
    pub session: Option<ClusterSessionState>,
}

impl ClusterSnapshot {
    /// The link state of one peer: `(connected, last_seen_age_ms)`. A peer
    /// with no link entry is not connected and was never seen.
    pub fn link_of(&self, device_id: &str) -> (bool, Option<u64>) {
        self.links
            .iter()
            .find(|link| link.device_id == device_id)
            .map(|link| (link.connected, link.last_seen_age_ms))
            .unwrap_or((false, None))
    }

    /// The three-bar link level of one peer: `0` when it has no link entry.
    pub fn link_level_of(&self, device_id: &str) -> u8 {
        self.links
            .iter()
            .find(|link| link.device_id == device_id)
            .map(|link| link.link_level)
            .unwrap_or(0)
    }

    /// Whether the peer is in the trust list.
    pub fn is_paired(&self, device_id: &str) -> bool {
        self.paired.iter().any(|peer| peer.device_id == device_id)
    }

    /// The refused row of one peer, if it has one.
    pub fn refused_of(&self, device_id: &str) -> Option<&RefusedPeer> {
        self.refused.iter().find(|peer| peer.device_id == device_id)
    }

    /// The replication state of one paired peer, if it has one.
    pub fn replication_of(&self, device_id: &str) -> Option<&PeerReplicationState> {
        self.replication
            .iter()
            .find(|state| state.device_id == device_id)
    }
}

/// The last six hex characters of the device id, or the whole id when it is
/// shorter (the `id 8f3c` short form of CLU-01).
pub fn short_id(device_id: &str) -> String {
    let trimmed = device_id.trim();
    let start = trimmed.len().saturating_sub(4);
    trimmed[start..].to_ascii_lowercase()
}

/// Whether `code` is a pairing code: exactly six ASCII digits (CLU-02).
pub fn is_pairing_code(code: &str) -> bool {
    code.len() == PAIRING_CODE_LEN && code.bytes().all(|byte| byte.is_ascii_digit())
}

/// The discovery port: advertise this device and list the peers found on the
/// LAN (CLU-01). Linux implements it with `mdns-sd` in `sb-cluster`; Android
/// with the platform `NsdManager` (`sb-adapter-android`, card 4).
pub trait ClusterDiscoveryPort {
    /// Start advertising `advert` and browsing the same service type.
    fn start(&mut self, advert: PeerAdvert) -> Result<(), PortError>;

    /// Stop advertising and browsing.
    fn stop(&mut self);

    /// The current peer list in discover order, with the adverts whose
    /// records stopped being fresh already expired (CLU-01).
    fn peers(&self) -> Vec<PeerAdvert>;

    /// Adverts the adapter browsed but could not read as a StatsBiker device,
    /// with the reason (CLU-01, issue 514), newest first. An adapter that
    /// records none answers empty; a dropped advert is never silent.
    fn ignored_adverts(&self) -> Vec<IgnoredAdvert> {
        Vec::new()
    }
}

/// The device-local trust store (`cluster_self`, `cluster_peers`; migration
/// 0035). Only public data: the private key lives in the OS keystore behind
/// `SecretPort`.
pub trait ClusterTrustStorePort {
    /// This installation's identity; `None` before the first start creates it.
    fn self_identity(&self) -> Result<Option<ThisDevice>, PortError>;

    /// Persist the identity fields (the certificate columns stay untouched).
    fn save_self_identity(&mut self, device: &ThisDevice) -> Result<(), PortError>;

    /// This device's certificate as `(pem, fingerprint)`; `None` until saved.
    fn certificate(&self) -> Result<Option<(String, String)>, PortError>;

    /// Persist this device's certificate PEM and its SHA-256 hex fingerprint.
    fn save_certificate(&mut self, pem: &str, fingerprint: &str) -> Result<(), PortError>;

    /// The paired peers (`state = paired`) in pairing order.
    fn peers(&self) -> Result<Vec<TrustedPeer>, PortError>;

    /// The refused peers (`state = refused`) in the order they were asked:
    /// devices refused without a pairing. A refusal beside a pairing is never
    /// stored here and never demotes the paired row (CLU-02, issue 544) — the
    /// service carries it separately beside the pairing.
    fn refused(&self) -> Result<Vec<RefusedPeer>, PortError>;

    /// Insert or update a paired peer; an existing refused row becomes paired
    /// with its new certificate and `paired_at_ms`.
    fn upsert_paired(&mut self, peer: &TrustedPeer) -> Result<(), PortError>;

    /// Insert or update a refused peer. A device that is in the trust list is
    /// left untouched: a refusal never demotes a paired row (CLU-02, issue
    /// 544); it keeps its state, certificate and pin.
    fn upsert_refused(&mut self, peer: &RefusedPeer) -> Result<(), PortError>;

    /// Remove one peer from the trust list (unpair).
    fn remove_peer(&mut self, device_id: &str) -> Result<(), PortError>;
}

/// What a dialing side intends with a connection (plan §5.3.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialIntent {
    /// A paired device reconnects with its pinned certificate — no code.
    Rejoin,
    /// A joiner presents the six-digit code shown on the accepting device.
    Pair { code: String },
}

/// The outcome of one connection handshake (plan §5.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkOutcome {
    /// The code was accepted; both sides pin each other's certificate.
    Paired {
        peer: PeerAdvert,
        cert_pem: String,
        fingerprint: String,
    },
    /// A paired device reconnected with its pinned certificate.
    Rejoined { peer: PeerAdvert },
    /// The other side refused with a reason.
    Refused {
        peer: PeerAdvert,
        reason: RefusalReason,
    },
    /// The code did not match; `attempts_left` is the remaining budget of the
    /// accepting device's session (0 means the session was invalidated).
    WrongCode { attempts_left: u8 },
}

/// The link port: one synchronous, blocking connection attempt with a timeout
/// (plan §5.1). The transport (TCP + mutual TLS + frames) lives in
/// `sb-cluster`.
pub trait ClusterLinkPort {
    /// Bind the listener at `preferred_port`, falling back to an OS port; the
    /// real port is returned (it goes into the SRV record).
    fn listen(&mut self, preferred_port: u16) -> Result<u16, PortError>;

    /// Accept one connection and run the accepting side of the handshake.
    fn accept_and_handshake(&mut self) -> Result<LinkOutcome, PortError>;

    /// Dial `addr:port` and run the joining side of the handshake.
    fn dial_and_handshake(
        &mut self,
        addr: &str,
        port: u16,
        intent: DialIntent,
    ) -> Result<LinkOutcome, PortError>;

    /// Send `Refuse { reason }` on the open connection and close it.
    fn send_refuse(&mut self, reason: RefusalReason) -> Result<(), PortError>;

    /// Close the current connection immediately.
    fn close(&mut self);
}

/// The identity port: load this device's identity, or create and persist it
/// on first use — 128-bit id, name, platform, self-signed certificate and the
/// private key in the OS keystore (`cluster-identity-key`).
pub trait ClusterIdentityPort {
    /// The loaded or newly created identity.
    fn ensure_identity(&mut self) -> Result<ThisDevice, PortError>;
}

/// The cluster service port: the runtime the use cases drive (plan §5.1).
///
/// Every operation answers with the full snapshot, never a delta, so the UI
/// can render statelessly (plan §5.5). A refused peer, an expired or cancelled
/// code and a version mismatch are states of the snapshot (`refused`, `pairing`
/// = `None`), not errors; a hard failure to start is the service's own
/// construction error.
pub trait ClusterServicePort {
    /// The current full state (this device, nearby, paired, refused, links,
    /// the shown pairing code).
    fn snapshot(&self) -> ClusterSnapshot;

    /// Refresh the discovery list now and renew the always-on discovery look
    /// when it is older than [`DISCOVERY_REFRESH_INTERVAL_MS`] (issue 509):
    /// the shell's 1 Hz `sb-cluster` lane calls this on every pass, so the
    /// look is renewed every interval and the contract reads `scanning` for
    /// the whole lifetime of the service. The service also refreshes the list
    /// on its own as adverts arrive and expire.
    fn refresh_discovery(&self);

    /// Re-arm the discovery look as of now (the cluster page opened or its
    /// Retry, `cluster_scan`): the snapshot reads `scanning` for the next
    /// [`DISCOVERY_REFRESH_INTERVAL_MS`]. Whether the look is still fresh or
    /// not, it starts again now.
    fn scan_discovery(&self);

    /// Open a pairing session: a new 16-byte secret, the code shown now, valid
    /// 120 s, rolling every 30 s; ten wrong codes invalidate it (CLU-02).
    fn start_pairing(&self) -> ClusterSnapshot;

    /// Close the running pairing session immediately (`code cancelled`).
    fn cancel_pairing(&self) -> ClusterSnapshot;

    /// Redeem the code shown on `device_id`: the joiner side of the pairing
    /// handshake. On success both sides pin each other's certificate and the
    /// `paired` rows are persisted.
    fn pair_with_code(&self, device_id: &str, code: &str) -> ClusterSnapshot;

    /// Connect to a paired device without a code (pin check only). The
    /// automatic rejoin is stopped for this peer until `connect` or a restart.
    fn connect(&self, device_id: &str) -> ClusterSnapshot;

    /// Close the connection to `device_id` and hold it closed until `connect`
    /// or a restart.
    fn disconnect(&self, device_id: &str) -> ClusterSnapshot;

    /// Remove `device_id` from the trust list, send `Refuse { reason: not in
    /// the trust list }` on an open connection and close it. Never a remote
    /// wipe: the other device keeps its own store.
    fn unpair(&self, device_id: &str) -> ClusterSnapshot;

    /// The adverts the discovery adapter dropped, with the reason (CLU-01,
    /// issue 514) — the diagnostics report carries them. An adapter that
    /// records none answers empty.
    fn ignored_adverts(&self) -> Vec<IgnoredAdvert> {
        Vec::new()
    }

    /// The cluster event log, newest first (issue 639, PLT-20, CLU-01): at
    /// most [`CLUSTER_LOG_LIMIT`] entries of the service's in-memory ring —
    /// timestamps, named events (link restored/lost, paired, pairing refused,
    /// unpaired, sync state), the captured device name, the state word and the
    /// reason word. Read-only diagnostics; a service that records none answers
    /// empty.
    fn cluster_log(&self) -> Vec<ClusterLogEntry> {
        Vec::new()
    }

    /// The in-memory frame trace, oldest first (issue #766): direction word
    /// and closed frame-kind word, payload-free, at most 256 entries.
    /// Replication (`Rep*`) frames are pinned — the newest 256 replication
    /// frames survive any keepalive flood (issue 779). Diagnostics export
    /// only — a service that traces none answers empty.
    fn frame_trace(&self) -> Vec<ClusterFrameTraceEntry> {
        Vec::new()
    }

    /// The per-peer replication lane notes (issue #766), sorted by peer
    /// device id, notes oldest first: the newest lane's payload-free note
    /// texts, at most 64 per peer. Diagnostics export only — a service that
    /// records none answers empty.
    fn lane_notes(&self) -> Vec<ClusterLaneNotes> {
        Vec::new()
    }

    /// The internal cluster link measurements for the diagnostics report
    /// export only (NFR-55 exception, issue 698): this device's own reach and
    /// its measurement window plus one measurement per linked peer (probe
    /// count, RTT p50/p95/max, loss, reconnects, link class and level). A
    /// service without a session or without measurements answers the default
    /// (no device, no links) — never an error.
    fn link_diagnostics(&self) -> ClusterLinkDiagnostics {
        ClusterLinkDiagnostics::default()
    }

    /// Publish the peripherals this device holds a live link to into the
    /// session inventory (CLU-15, plan §4.1): the shell's cluster lane feeds
    /// this from the session owner's device registry every pass. The default
    /// is a no-op until the session lane is wired (CS-04 onward).
    fn publish_peripherals(&self, _peripherals: &[PublishedPeripheral]) {}

    /// Install the shell's receiver of applied remote changes (issue 692):
    /// the service calls it once per committed remote record so the shell
    /// reloads its cached settings. The default is a no-op (test doubles).
    fn set_apply_sink(&self, _sink: std::sync::Arc<dyn crate::ClusterApplySink>) {}

    /// Wake the replication pump of every link: this device committed a local
    /// store change (issue 692), so the next engine step goes out now instead
    /// of at the `LINK_POLL` tick. The default is a no-op (test doubles).
    fn notify_local_change(&self) {}

    /// Publish this member's remembered device list into the read-only
    /// `KNOWN` section of the session state (Q66 = b, CLU-15): names, roles
    /// and priority only. The store's `remembered_devices` stays device-local.
    /// The default is a no-op until the session lane is wired.
    fn publish_known_devices(&self, _devices: &[crate::KnownDevice]) {}

    /// Publish one proxied reading from a peripheral this device owns
    /// (CLU-16): the owner receipt timestamp travels with the sample; every
    /// other member receives it with the `via <device>` label.
    fn publish_reading(&self, _reading: &ProxiedReading) {}

    /// Send one command for a peripheral — routed to the owner, written by
    /// the owner under its on-demand permit and acknowledged back (CLU-07,
    /// CLU-16). There is no `take_over` call (Q65 = a).
    fn send_command(&self, _command: &SessionCommand) {}

    /// CLU-16 (issue 734): install the receiver of commands routed to this
    /// member as the owner of a peripheral. The lane hands an accepted command
    /// here; the shell writes it and reports the outcome through
    /// [`Self::complete_command`].
    fn set_command_sink(&self, _sink: std::sync::Arc<dyn ClusterCommandSink>) {}

    /// CLU-16 (issue 734): the owner's shell reports whether the trainer write
    /// of one accepted routed command completed; the lane sends the ack.
    fn complete_command(&self, _command_id: &str, _wrote: bool) {}

    /// Record one named event in the Diagnostics cluster log (issue 734: the
    /// desired-value and command path); unknown kinds record nothing beyond
    /// the ring's own rules.
    fn note_event(
        &self,
        _kind: ClusterLogKind,
        _device_name: &str,
        _state: Option<&str>,
        _reason: Option<&str>,
    ) {
    }

    /// The live readings proxied from other members' peripherals (CLU-16),
    /// fresh only — a stream whose last reading is older than
    /// `PROXY_STALE_MS` is left out (LIVE-06); empty when no session runs.
    fn proxied_readings(&self) -> Vec<ProxiedReading> {
        Vec::new()
    }

    /// The recent acknowledgements of routed commands this member received
    /// (CLU-16): `command_id` correlates each with the [`SessionCommand`]
    /// sent; oldest first.
    fn command_acks(&self) -> Vec<SessionCommandAck> {
        Vec::new()
    }

    /// Publish the session's one ride id (CLU-08, issue 695).
    fn session_ride(&self, _ride_id: &str) {}

    /// Publish the adjusted plan object being executed (CLU-09, issue 695):
    /// `plan` is the PlanDto JSON.
    fn session_plan(&self, _plan_id: &str, _plan: &str, _at_ms: i64) {}

    /// Publish one plain desired value (CLU-08, issue 695) of the ride `ride_id`.
    fn session_desired(&self, _key: &str, _value: &str, _at_ms: i64, _ride_id: &str) {}

    /// Submit one one-shot action event of the ride `ride_id` (CLU-08, CLU-10,
    /// issue 695); synchronous and fire-and-forget so the ride lane never
    /// blocks on the session.
    fn session_event(
        &self,
        _id: &str,
        _action: sb_domain::cluster_session::SessionAction,
        _requested_at_ms: i64,
        _ride_id: &str,
    ) {
    }

    /// Publish the host's ride position words of one tick (CLU-08, CLU-09,
    /// issue 695).
    fn session_position(&self, _position: &crate::ClusterRidePosition) {}

    /// Publish one 1 Hz sample of an owner-published metric series of the ride
    /// `ride_id` (CLU-08, issue 695).
    fn session_metric(
        &self,
        _peripheral_id: &str,
        _metric: &str,
        _value: i64,
        _at_ms: i64,
        _ride_id: &str,
    ) {
    }

    /// The read of the replicated session document (CLU-08, CLU-09, issue
    /// 695): `None` when no session/document exists.
    fn session_document(&self) -> Option<crate::ClusterRideRead> {
        None
    }
}

/// A snapshot with the pairing window computed against `clock` (the use case
/// helper shared by the DTO mapping): `(code, valid_for_ms, rolls_in_ms)`.
/// `None` when no session runs or its 120 s window has closed.
pub fn pairing_view(
    snapshot: &ClusterSnapshot,
    clock: &dyn ClockPort,
) -> Option<(String, u64, u64)> {
    let pairing = snapshot.pairing.as_ref()?;
    let now_ms = clock.epoch_millis() as i64;
    let elapsed = now_ms - pairing.issued_at_ms;
    if !(0..PAIRING_CODE_VALID_MS).contains(&elapsed) {
        return None;
    }
    let valid_for_ms = (PAIRING_CODE_VALID_MS - elapsed) as u64;
    let remainder = elapsed % PAIRING_ROLL_MS;
    let rolls_in_ms = (PAIRING_ROLL_MS - remainder) as u64;
    Some((pairing.code.clone(), valid_for_ms, rolls_in_ms))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::ClockPort;

    struct FixedClock(u64);
    impl ClockPort for FixedClock {
        fn epoch_millis(&self) -> u64 {
            self.0
        }
        fn monotonic_millis(&self) -> u64 {
            self.0
        }
    }

    #[test]
    fn the_fixed_clock_answers_both_clock_questions() {
        let clock = FixedClock(1_234);
        assert_eq!(clock.epoch_millis(), 1_234);
        assert_eq!(clock.monotonic_millis(), 1_234);
    }

    #[test]
    fn the_contract_words_round_trip_and_unknown_words_are_none() {
        for word in ["wired", "wifi", "unknown"] {
            let kind = ClusterTransportKind::parse(word).unwrap();
            assert_eq!(kind.word(), word);
        }
        assert_eq!(ClusterTransportKind::parse("5g"), None);
        for word in ["laptop", "phone"] {
            let platform = ClusterPlatform::parse(word).unwrap();
            assert_eq!(platform.word(), word);
        }
        assert_eq!(ClusterPlatform::parse("tv"), None);
        for reason in RefusalReason::ALL {
            assert_eq!(RefusalReason::parse(reason.word()), Some(reason));
        }
        assert_eq!(RefusalReason::parse("other"), None);
        for reason in AdvertIgnoreReason::ALL {
            assert_eq!(AdvertIgnoreReason::parse(reason.word()), Some(reason));
        }
        assert_eq!(AdvertIgnoreReason::parse("anything"), None);
        for state in [
            ClusterDiscoveryState::Scanning,
            ClusterDiscoveryState::Settled,
        ] {
            assert_eq!(ClusterDiscoveryState::parse(state.word()), Some(state));
        }
        assert_eq!(ClusterDiscoveryState::parse("ready"), None);
    }

    #[test]
    fn the_pairing_outcomes_carry_their_words_and_detail() {
        // CLU-02 (issue 515): the outcome states are contract words; only a
        // `wrong code` carries attempts and only a `refused` carries a reason.
        let outcomes = [
            (PairingOutcome::Paired, "paired"),
            (PairingOutcome::WrongCode { attempts_left: 3 }, "wrong code"),
            (PairingOutcome::Expired, "expired"),
            (PairingOutcome::Cancelled, "cancelled"),
            (
                PairingOutcome::Refused {
                    reason: RefusalReason::ProtocolVersion,
                },
                "refused",
            ),
            (
                PairingOutcome::Failed {
                    reason: PairingFailure::Unknown,
                },
                "failed",
            ),
        ];
        for (outcome, word) in outcomes {
            assert_eq!(outcome.word(), word);
        }
        assert_eq!(
            PairingOutcome::WrongCode { attempts_left: 3 }.attempts_left(),
            Some(3)
        );
        assert_eq!(PairingOutcome::Paired.attempts_left(), None);
        assert_eq!(PairingOutcome::Expired.attempts_left(), None);
        assert_eq!(PairingOutcome::Cancelled.attempts_left(), None);
        assert_eq!(
            PairingOutcome::Failed {
                reason: PairingFailure::Unknown
            }
            .attempts_left(),
            None
        );
        assert_eq!(
            PairingOutcome::Refused {
                reason: RefusalReason::DataVersion
            }
            .refusal_reason(),
            Some(RefusalReason::DataVersion)
        );
        assert_eq!(
            PairingOutcome::WrongCode { attempts_left: 3 }.refusal_reason(),
            None
        );
        // A wire refusal maps expired/cancelled to their explicit states and
        // keeps the other reasons as a refusal.
        assert_eq!(
            PairingOutcome::from_refusal(RefusalReason::CodeExpired),
            PairingOutcome::Expired
        );
        assert_eq!(
            PairingOutcome::from_refusal(RefusalReason::CodeCancelled),
            PairingOutcome::Cancelled
        );
        assert_eq!(
            PairingOutcome::from_refusal(RefusalReason::ProtocolVersion),
            PairingOutcome::Refused {
                reason: RefusalReason::ProtocolVersion
            }
        );
        // A wrong code with zero attempts left is the cancelled session.
        assert_eq!(PairingOutcome::wrong_code(0), PairingOutcome::Cancelled);
        assert_eq!(
            PairingOutcome::wrong_code(4),
            PairingOutcome::WrongCode { attempts_left: 4 }
        );
    }

    #[test]
    fn the_pairing_failure_words_round_trip_and_name_every_fail_path() {
        // CLU-02 (issue 542): one contract word per fail path of the pairing
        // handshake plus the explicit `unknown` bucket; every failed outcome
        // answers its reason word and no other detail.
        let words: Vec<&str> = PairingFailure::ALL
            .iter()
            .map(|reason| reason.word())
            .collect();
        assert_eq!(words.len(), 8);
        let mut unique = words.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(
            unique.len(),
            words.len(),
            "every failure word is distinct: {words:?}"
        );
        assert_eq!(words[7], "unknown", "unknown is the last word");
        for reason in PairingFailure::ALL {
            assert_eq!(PairingFailure::parse(reason.word()), Some(reason));
            let outcome = PairingOutcome::Failed { reason };
            assert_eq!(outcome.word(), "failed");
            assert_eq!(outcome.failure_reason(), Some(reason));
            assert_eq!(outcome.refusal_reason(), None);
            assert_eq!(outcome.attempts_left(), None);
        }
        assert_eq!(PairingFailure::parse("something else"), None);
        assert_eq!(PairingOutcome::Paired.failure_reason(), None);
    }

    #[test]
    fn the_short_id_is_the_last_four_hex_and_a_code_is_six_digits() {
        assert_eq!(short_id("9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3C"), "8f3c");
        assert_eq!(short_id("ab"), "ab");
        assert!(is_pairing_code("418907"));
        assert!(!is_pairing_code("41890"));
        assert!(!is_pairing_code("41890a"));
        assert!(!is_pairing_code("418 907"));
    }

    #[test]
    fn the_snapshot_helpers_find_links_paired_and_refused_rows() {
        let snapshot = ClusterSnapshot {
            this_device: ThisDevice {
                id: "self".to_string(),
                short_id: "self".to_string(),
                name: "LP".to_string(),
                platform: ClusterPlatform::Laptop,
                transport: ClusterTransportKind::Unknown,
            },
            nearby: Vec::new(),
            paired: vec![TrustedPeer {
                device_id: "p1".to_string(),
                name: "Phone".to_string(),
                platform: ClusterPlatform::Phone,
                cert_fingerprint: "ab".to_string(),
                cert_pem: "pem".to_string(),
                paired_at_ms: 1,
            }],
            refused: vec![RefusedPeer {
                device_id: "p2".to_string(),
                name: "Other".to_string(),
                platform: ClusterPlatform::Laptop,
                asked_at_ms: 2,
                reason: RefusalReason::DataVersion,
            }],
            links: vec![ClusterPeerLink {
                device_id: "p1".to_string(),
                connected: true,
                last_seen_age_ms: Some(400),
                link_level: 3,
            }],
            pairing: Some(PairingCode {
                code: "418907".to_string(),
                issued_at_ms: 100_000,
            }),
            pairing_outcome: None,
            protocol_version: 2,
            data_version: 36,
            replication: vec![PeerReplicationState {
                device_id: "p1".to_string(),
                state: crate::ReplicationState::Current,
                pending_count: 0,
                last_converged_at_ms: Some(100_000),
                last_hlc: None,
            }],
            discovery: ClusterDiscoveryState::Settled,
            session: None,
            cluster_status: sb_domain::cluster_status::ClusterStatus::NoSession,
        };
        assert!(snapshot.is_paired("p1"));
        assert_eq!(
            snapshot.replication_of("p1").map(|state| state.state),
            Some(crate::ReplicationState::Current)
        );
        assert!(snapshot.replication_of("p2").is_none());
        assert!(!snapshot.is_paired("p2"));
        assert_eq!(snapshot.link_of("p1"), (true, Some(400)));
        assert_eq!(snapshot.link_of("unknown"), (false, None));
        assert_eq!(snapshot.link_level_of("p1"), 3);
        assert_eq!(snapshot.link_level_of("unknown"), 0);
        assert_eq!(
            snapshot.refused_of("p2").map(|row| row.reason),
            Some(RefusalReason::DataVersion)
        );
        assert!(snapshot.refused_of("p1").is_none());
        // The pairing window view at 100 s elapsed: 20 s valid left and 20 s
        // to the next 30 s roll (100 s mod 30 s = 10 s).
        let view = pairing_view(&snapshot, &FixedClock(200_000)).unwrap();
        assert_eq!(view, ("418907".to_string(), 20_000, 20_000));
        assert!(pairing_view(&snapshot, &FixedClock(220_000)).is_none());
        assert!(pairing_view(&snapshot, &FixedClock(99_000)).is_none());
    }

    /// A service that implements only the core methods: the session methods
    /// of [`ClusterServicePort`] keep their no-op defaults until the session
    /// lane is wired (CS-04 onward), and the default bodies are exercised
    /// here (CS-03).
    struct CoreOnlyService;

    fn empty_snapshot() -> ClusterSnapshot {
        ClusterSnapshot {
            this_device: ThisDevice {
                id: "self".to_string(),
                short_id: "self".to_string(),
                name: "LP".to_string(),
                platform: ClusterPlatform::Laptop,
                transport: ClusterTransportKind::Unknown,
            },
            nearby: Vec::new(),
            paired: Vec::new(),
            refused: Vec::new(),
            links: Vec::new(),
            pairing: None,
            pairing_outcome: None,
            protocol_version: CLUSTER_PROTOCOL_VERSION,
            data_version: 40,
            replication: Vec::new(),
            discovery: ClusterDiscoveryState::Settled,
            session: None,
            cluster_status: sb_domain::cluster_status::ClusterStatus::NoSession,
        }
    }

    impl ClusterServicePort for CoreOnlyService {
        fn snapshot(&self) -> ClusterSnapshot {
            empty_snapshot()
        }
        fn refresh_discovery(&self) {}
        fn scan_discovery(&self) {}
        fn start_pairing(&self) -> ClusterSnapshot {
            self.snapshot()
        }
        fn cancel_pairing(&self) -> ClusterSnapshot {
            self.snapshot()
        }
        fn pair_with_code(&self, _device_id: &str, _code: &str) -> ClusterSnapshot {
            self.snapshot()
        }
        fn connect(&self, _device_id: &str) -> ClusterSnapshot {
            self.snapshot()
        }
        fn disconnect(&self, _device_id: &str) -> ClusterSnapshot {
            self.snapshot()
        }
        fn unpair(&self, _device_id: &str) -> ClusterSnapshot {
            self.snapshot()
        }
    }

    #[test]
    fn the_session_service_methods_default_to_noops_and_no_readings() {
        let service = CoreOnlyService;
        service.publish_peripherals(&[]);
        service.publish_reading(&crate::ProxiedReading {
            peripheral_id: "hr".to_string(),
            metric: "heart_rate".to_string(),
            value: 142,
            owner_receipt_ms: 1_000,
            via_device_id: "peer".to_string(),
        });
        service.send_command(&crate::SessionCommand {
            command_id: "c1".to_string(),
            peripheral_id: "trainer".to_string(),
            action: "set_target".to_string(),
            value: Some(210),
            fence: 7,
            requested_at_ms: 1_000,
        });
        struct DummySink;
        impl ClusterCommandSink for DummySink {
            fn command(&self, _command: &crate::SessionCommand, _fence: u64) {}
        }
        let sink = DummySink;
        sink.command(
            &crate::SessionCommand {
                command_id: "c1".to_string(),
                peripheral_id: "trainer".to_string(),
                action: "set_target".to_string(),
                value: Some(210),
                fence: 7,
                requested_at_ms: 1_000,
            },
            7,
        );
        service.set_command_sink(std::sync::Arc::new(sink));
        service.complete_command("c1", true);
        service.note_event(
            ClusterLogKind::DesiredProposed,
            "self",
            Some("scale"),
            Some("value=100"),
        );
        assert!(service.proxied_readings().is_empty());
        assert!(service.ignored_adverts().is_empty());
        assert!(service.cluster_log().is_empty());
        assert!(service.snapshot().session.is_none());
    }

    /// PLT-20, CLU-01 (issue 639): the six event-kind words and their parse
    /// round trip; an unknown word is `None`, never a fallback.
    #[test]
    fn plt20_clu01_the_cluster_log_kind_words_round_trip() {
        let kinds = [
            (ClusterLogKind::LinkRestored, "linkRestored"),
            (ClusterLogKind::LinkLost, "linkLost"),
            (ClusterLogKind::Paired, "paired"),
            (ClusterLogKind::PairingRefused, "pairingRefused"),
            (ClusterLogKind::Unpaired, "unpaired"),
            (ClusterLogKind::SyncState, "syncState"),
            (ClusterLogKind::DialFailed, "dialFailed"),
            (ClusterLogKind::SessionFormed, "sessionFormed"),
            (ClusterLogKind::SessionAdopted, "sessionAdopted"),
            (ClusterLogKind::LeaderChanged, "leaderChanged"),
            (ClusterLogKind::JoinRefused, "joinRefused"),
            (ClusterLogKind::SessionFault, "sessionFault"),
            (ClusterLogKind::PairingStarted, "pairingStarted"),
            (ClusterLogKind::PairingCodeRejected, "pairingCodeRejected"),
            (ClusterLogKind::SessionQuorum, "sessionQuorum"),
            (ClusterLogKind::SessionMember, "sessionMember"),
            (ClusterLogKind::SessionPermit, "sessionPermit"),
            (ClusterLogKind::DesiredProposed, "desiredProposed"),
            (ClusterLogKind::DesiredApplied, "desiredApplied"),
            (ClusterLogKind::DesiredRefused, "desiredRefused"),
            (ClusterLogKind::CommandSent, "commandSent"),
            (ClusterLogKind::CommandAcked, "commandAcked"),
            (ClusterLogKind::CommandRefused, "commandRefused"),
            (ClusterLogKind::CommandWritten, "commandWritten"),
        ];
        for (kind, word) in kinds {
            assert_eq!(kind.word(), word);
            assert_eq!(ClusterLogKind::parse(word), Some(kind));
        }
        assert_eq!(ClusterLogKind::parse("frame"), None);
        assert_eq!(crate::CLUSTER_LOG_LIMIT, 256);
        assert_eq!(crate::CLUSTER_LOG_VIEW_LIMIT, 50);
    }

    #[test]
    fn the_cluster_error_maps_to_the_port_error_with_its_reason() {
        let error = ClusterError::IncompatibleVersion("data version");
        let port: PortError = error.clone().into();
        assert!(port.to_string().contains("data version"));
        assert!(matches!(port, PortError::Cluster(_)));
        assert_eq!(ClusterError::CodeExpired.to_string(), "code expired");
        assert_eq!(ClusterError::WrongCode.to_string(), "wrong code");
        assert_eq!(ClusterError::CodeInvalidated.to_string(), "code cancelled");
        assert_eq!(
            ClusterError::NotTrusted.to_string(),
            "not in the trust list"
        );
        assert_eq!(
            ClusterError::Unreachable("x".into()).to_string(),
            "unreachable: x"
        );
        assert_eq!(ClusterError::Unsupported("y").to_string(), "unsupported: y");
    }
}
