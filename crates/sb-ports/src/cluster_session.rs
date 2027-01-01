//! The cluster session port (Cluster-Session plan §4.1, §4.5, §4.6, §4.7;
//! CLU-03, CLU-06, CLU-07, CLU-10, CLU-15, CLU-19, PLT-03, PLT-13).
//!
//! The session's contract between the inside and the adapters:
//!
//! * [`ClusterSessionStorePort`] — the device-local restart cache of the
//!   session (three tables, migration 40): the one meta row (`session_id`,
//!   `ride_id`, this device's role, the session fence and the phase), the
//!   last known roster and the last known permit rows. A session itself lives
//!   in memory; the rows make a restarting member rejoin as `joining`
//!   (Q64 = a);
//! * [`ClusterSessionState`] — the session block of
//!   [`ClusterSnapshot`](crate::ClusterSnapshot), what the session lane
//!   publishes for the use case;
//! * the input shapes of the four new [`ClusterServicePort`] methods
//!   (`publish_peripherals`, `publish_reading`, `send_command`,
//!   `proxied_readings`): what the shell's lane feeds from the device registry
//!   and the readings the owner proxies to every member.
//!
//! **NFR-55 by construction**: no type here carries the internal weight or
//! the reach. A lease carries the peripheral's **link score** (1–3, the three
//! bars the UI shows) and the measurements behind it; the election weight
//! stays in `sb-domain::cluster_session` and never reaches a view or a DTO.
//!
//! **No `take_over`** (Q65 = a): the cluster elects and heals itself, so the
//! service port has no take-over call and the command registry stays at 8.
//!
//! [`ClusterServicePort`]: crate::ClusterServicePort

use sb_domain::{MemberKind, Presence, SessionRole};

use crate::cluster::{ClusterPlatform, ClusterTransportKind};
use crate::error::PortError;

/// The peripheral link score (1–3, the three bars; §8.7.1) — the only score
/// a lease carries. The internal weight never leaves the domain.
pub use sb_domain::cluster_session::LinkScore;

/// The raw window counts and RTT percentiles of a link (diagnostics export
/// only, NFR-55 exception).
pub use sb_domain::cluster_session::WindowStats;

/// The session sub-version of the `SessHello` handshake (plan §4.2, §4.7) —
/// the same number the domain owns (`SESSION_PROTO`).
pub use sb_domain::cluster_session::SESSION_PROTO;

/// Raw payload bytes per `SessMsg` chunk (plan §4.2, §4.7): 1900 bytes are
/// 3800 hex characters, which with the frame header stays under the 4 KiB
/// frame limit (`CLUSTER_MAX_FRAME_BYTES`).
pub use sb_domain::cluster_session::SESSION_CHUNK_RAW_BYTES;

/// The largest reassembled session message (plan §4.2, §4.7): 1 MiB.
pub use sb_domain::cluster_session::SESSION_MAX_MESSAGE_BYTES;

/// The membership role of one row (§4.6 `role`): `main` | `mirrored` |
/// `joining` | `lost` | `displayOnly` (CLU-03, CLU-13).
///
/// The store column uses `display_only` for the last word (the CHECK of
/// migration 40); [`SessionMemberRole::storage_word`] answers that form and
/// [`SessionMemberRole::word`] the contract word the DTO carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionMemberRole {
    Main,
    Mirrored,
    Joining,
    Lost,
    DisplayOnly,
}

impl SessionMemberRole {
    /// Every role, in the order of the contract words.
    pub const ALL: [SessionMemberRole; 5] = [
        SessionMemberRole::Main,
        SessionMemberRole::Mirrored,
        SessionMemberRole::Joining,
        SessionMemberRole::Lost,
        SessionMemberRole::DisplayOnly,
    ];

    /// The contract word of the DTO (`main` | `mirrored` | `joining` |
    /// `lost` | `displayOnly`).
    pub fn word(self) -> &'static str {
        match self {
            SessionMemberRole::Main => "main",
            SessionMemberRole::Mirrored => "mirrored",
            SessionMemberRole::Joining => "joining",
            SessionMemberRole::Lost => "lost",
            SessionMemberRole::DisplayOnly => "displayOnly",
        }
    }

    /// The store word of the migration-40 CHECK (`main` | `mirrored` |
    /// `joining` | `lost` | `display_only`).
    pub fn storage_word(self) -> &'static str {
        match self {
            SessionMemberRole::Main => "main",
            SessionMemberRole::Mirrored => "mirrored",
            SessionMemberRole::Joining => "joining",
            SessionMemberRole::Lost => "lost",
            SessionMemberRole::DisplayOnly => "display_only",
        }
    }

    /// Parse a contract word; an unknown word is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.word() == word)
    }

    /// Parse a stored word (the migration-40 CHECK form); `None` for an
    /// unknown word.
    pub fn parse_storage(word: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|role| role.storage_word() == word)
    }

    /// The role of a member from its session role and kind (CLU-13): a
    /// display-only member reads `displayOnly`, every other member its role.
    pub fn from_parts(role: SessionRole, kind: MemberKind) -> Self {
        if kind.is_display_only() {
            return SessionMemberRole::DisplayOnly;
        }
        match role {
            SessionRole::Main => SessionMemberRole::Main,
            SessionRole::Mirrored => SessionMemberRole::Mirrored,
            SessionRole::Joining => SessionMemberRole::Joining,
            SessionRole::Lost => SessionMemberRole::Lost,
        }
    }
}

/// The phase of the session (`cluster_session_meta.state`, plan §4.5):
/// `pre` before Start, then `running` | `paused` | `finished`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionPhase {
    Pre,
    Running,
    Paused,
    Finished,
}

impl SessionPhase {
    /// Every phase, in the order of the contract words.
    pub const ALL: [SessionPhase; 4] = [
        SessionPhase::Pre,
        SessionPhase::Running,
        SessionPhase::Paused,
        SessionPhase::Finished,
    ];

    /// The store/contract word (`pre` | `running` | `paused` | `finished`).
    pub fn word(self) -> &'static str {
        match self {
            SessionPhase::Pre => "pre",
            SessionPhase::Running => "running",
            SessionPhase::Paused => "paused",
            SessionPhase::Finished => "finished",
        }
    }

    /// Parse a contract word; an unknown word is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|phase| phase.word() == word)
    }
}

/// The one row of `cluster_session_meta` (migration 40, plan §4.5): the
/// device-local restart cache identity of the running session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterSessionMeta {
    /// 32 hex characters, created when the session forms (§4.8).
    pub session_id: String,
    /// The one ride id of the session; `None` before Start (CLU-08).
    pub ride_id: Option<String>,
    /// This device's role (`main` | `mirrored` | `joining` | `lost`); the
    /// store CHECK has no `display_only` for the meta row.
    pub self_role: SessionRole,
    /// The committed session fence (the leader-change log index, CLU-06).
    pub session_fence: u64,
    pub state: SessionPhase,
    pub started_at_ms: i64,
    pub updated_at_ms: i64,
}

/// One row of `cluster_session_members` (migration 40, plan §4.5): the last
/// known roster row of one device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterSessionMemberRow {
    pub session_id: String,
    pub device_id: String,
    pub name: String,
    pub platform: ClusterPlatform,
    pub role: SessionMemberRole,
    pub presence: Presence,
    pub updated_at_ms: i64,
}

/// One row of `cluster_session_permits` (migration 40, plan §4.5): the last
/// known owner + active permit of one peripheral (the on-demand permit of
/// CLU-07, no standing lease).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterSessionPermitRow {
    pub session_id: String,
    pub peripheral_id: String,
    /// The owner (only writer) of the peripheral's link.
    pub holder_device_id: String,
    pub fence: u64,
    pub expires_at_ms: i64,
}

/// The device-local session store (`cluster_session_meta`,
/// `cluster_session_members`, `cluster_session_permits`; migration 40, plan
/// §4.5).
/// Synchronous, no `serde`, no runtime: the SQLite adapter implements it and
/// `sb-testkit` keeps an in-memory double.
pub trait ClusterSessionStorePort {
    /// The one meta row (`id = 1`), or `None` while no session was recorded.
    fn session_meta(&self) -> Result<Option<ClusterSessionMeta>, PortError>;

    /// Insert or update the one meta row.
    fn save_session_meta(&mut self, meta: &ClusterSessionMeta) -> Result<(), PortError>;

    /// The roster rows of `session_id`, ordered by device id.
    fn session_members(&self, session_id: &str) -> Result<Vec<ClusterSessionMemberRow>, PortError>;

    /// Replace the whole roster of `session_id` in one transaction (the last
    /// known roster, §4.5).
    fn replace_session_members(
        &mut self,
        session_id: &str,
        members: &[ClusterSessionMemberRow],
    ) -> Result<(), PortError>;

    /// The permit rows of `session_id`, ordered by peripheral id.
    fn session_permits(&self, session_id: &str) -> Result<Vec<ClusterSessionPermitRow>, PortError>;

    /// Insert or update one permit row (one per `(session_id, peripheral_id)`).
    fn save_session_permit(&mut self, permit: &ClusterSessionPermitRow) -> Result<(), PortError>;

    /// Remove one peripheral's permit row (the owner released it or the
    /// peripheral left the inventory).
    fn remove_session_permit(
        &mut self,
        session_id: &str,
        peripheral_id: &str,
    ) -> Result<(), PortError>;

    /// The session ended (clean leave, unpair or last member): every row of
    /// the three tables is cleared. Idempotent.
    fn clear_cluster_session(&mut self) -> Result<(), PortError>;
}

/// The quorum block of the session state (`QUORUM` section, CLU-06):
/// `members` = N, `quorum` = floor(N/2)+1 from N = 3 and 1 for N = 1 and the
/// N = 2 pair rule (`pair = true`, only the Main participates).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClusterSessionQuorum {
    pub members: u32,
    pub quorum: u32,
    pub held: bool,
    /// The N = 2 pair rule: one voter (the Main), the Mirror a learner.
    pub pair: bool,
}

/// One row of the membership / inventory table (`MEMBERS`, CLU-03, CLU-15,
/// CLU-19): the role, presence, ownership and kind of one device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterSessionMember {
    pub device_id: String,
    pub name: String,
    pub platform: ClusterPlatform,
    pub role: SessionMemberRole,
    pub presence: Presence,
    pub transport: ClusterTransportKind,
    /// The peripheral kinds (or ids) this member currently owns.
    pub owns: Vec<String>,
    /// CLU-13: `true` for a display-only member.
    pub display_only: bool,
}

/// The capability word of a peripheral (`control` | `read`, CLU-15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PeripheralCapability {
    Control,
    Read,
}

impl PeripheralCapability {
    /// The contract word (`control` | `read`).
    pub fn word(self) -> &'static str {
        match self {
            PeripheralCapability::Control => "control",
            PeripheralCapability::Read => "read",
        }
    }

    /// Parse a contract word; an unknown word is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "control" => Some(PeripheralCapability::Control),
            "read" => Some(PeripheralCapability::Read),
            _ => None,
        }
    }
}

/// The row state of a peripheral (`LEASES`, CLU-18): `permit` while an
/// active permit is held, `lost` when no member can reach it, `halted` when
/// the quorum is gone and writes stopped, `stale` when the metrics stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PeripheralState {
    Permit,
    Lost,
    Halted,
    Stale,
}

impl PeripheralState {
    /// Every state, in the order of the contract words.
    pub const ALL: [PeripheralState; 4] = [
        PeripheralState::Permit,
        PeripheralState::Lost,
        PeripheralState::Halted,
        PeripheralState::Stale,
    ];

    /// The contract word (`permit` | `lost` | `halted` | `stale`).
    pub fn word(self) -> &'static str {
        match self {
            PeripheralState::Permit => "permit",
            PeripheralState::Lost => "lost",
            PeripheralState::Halted => "halted",
            PeripheralState::Stale => "stale",
        }
    }

    /// Parse a contract word; an unknown word is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.word() == word)
    }
}

/// The active on-demand permit of one peripheral (CLU-07): holder, fence and
/// expiry from the Main's replicated monotonic clock. The DTO answers
/// `expiresInMs` = the remaining validity at the read instant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterSessionPermit {
    /// The owner (only writer) holding the permit.
    pub holder_device_id: String,
    pub fence: u64,
    pub expires_at_ms: i64,
}

/// One row of the peripheral inventory with its owner and active permit
/// (`LEASES`, CLU-15, CLU-19): the link score 1–3 with the measurements
/// behind it, the owner, the capability word, the optional proxied path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterSessionLease {
    pub peripheral_id: String,
    pub name: String,
    /// The peripheral kind word (`trainer` | `heart_rate` | `power` |
    /// `cadence`).
    pub kind: String,
    pub owner_device_id: String,
    pub owner_device_name: String,
    pub capability: PeripheralCapability,
    /// The link score 1–3 (the three bars, §8.7.1); never the weight.
    pub score: LinkScore,
    pub rssi_dbm: Option<i16>,
    pub rtt_p95_ms: Option<u32>,
    pub loss_permille: Option<u32>,
    /// `None` while nothing is written (on-demand permit, CLU-07).
    pub active_permit: Option<ClusterSessionPermit>,
    pub state: PeripheralState,
    pub via_device_id: Option<String>,
    pub via_device_name: Option<String>,
    pub received_age_ms: Option<u64>,
}

/// The eleven announcement kinds of the reserved notice rail (CLU-12): the
/// eight drawn kinds of DSN-10, the `no eligible Main` standing notice CLU-05
/// requires, the standing `record only` notice of CLU-15 (no trainer in the
/// inventory) and the quiet `not applied` notice of CLU-10's acknowledgement
/// rule (a control unacknowledged after ≈ 5 s, one notice, the screen
/// unchanged). The DTO carries the snake_case word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionNoticeKind {
    RoleChange,
    LinkStep,
    QuorumLoss,
    QuorumRestored,
    ControllerChange,
    PeripheralLost,
    ClaimConflict,
    NoEligibleMain,
    PairingRequest,
    /// CLU-15: the standing record-only notice — no trainer in the inventory
    /// at Start (`No trainer · record only`), naming the missing trainer; it
    /// clears itself when a controllable trainer is published mid-ride.
    RecordOnly,
    NotApplied,
}

impl SessionNoticeKind {
    /// Every kind, in the order of the contract words.
    pub const ALL: [SessionNoticeKind; 11] = [
        SessionNoticeKind::RoleChange,
        SessionNoticeKind::LinkStep,
        SessionNoticeKind::QuorumLoss,
        SessionNoticeKind::QuorumRestored,
        SessionNoticeKind::ControllerChange,
        SessionNoticeKind::PeripheralLost,
        SessionNoticeKind::ClaimConflict,
        SessionNoticeKind::NoEligibleMain,
        SessionNoticeKind::PairingRequest,
        SessionNoticeKind::RecordOnly,
        SessionNoticeKind::NotApplied,
    ];

    /// The contract word (`role_change`, `link_step`, …).
    pub fn word(self) -> &'static str {
        match self {
            SessionNoticeKind::RoleChange => "role_change",
            SessionNoticeKind::LinkStep => "link_step",
            SessionNoticeKind::QuorumLoss => "quorum_loss",
            SessionNoticeKind::QuorumRestored => "quorum_restored",
            SessionNoticeKind::ControllerChange => "controller_change",
            SessionNoticeKind::PeripheralLost => "peripheral_lost",
            SessionNoticeKind::ClaimConflict => "claim_conflict",
            SessionNoticeKind::NoEligibleMain => "no_eligible_main",
            SessionNoticeKind::PairingRequest => "pairing_request",
            SessionNoticeKind::RecordOnly => "record_only",
            SessionNoticeKind::NotApplied => "not_applied",
        }
    }

    /// Parse a contract word; an unknown word is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.word() == word)
    }
}

/// The severity of one notice (CLU-12 allows `info` or `warning`; the UI's
/// success tone of the drawn restoration notice is a style variant, not a
/// severity).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoticeSeverity {
    Info,
    Warning,
}

impl NoticeSeverity {
    /// The contract word (`info` | `warning`).
    pub fn word(self) -> &'static str {
        match self {
            NoticeSeverity::Info => "info",
            NoticeSeverity::Warning => "warning",
        }
    }

    /// Parse a contract word; an unknown word is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "info" => Some(NoticeSeverity::Info),
            "warning" => Some(NoticeSeverity::Warning),
            _ => None,
        }
    }
}

/// The newest notice of the session (`notice` block of the session DTO):
/// kind, severity and instant. The DTO carries the newest only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterSessionNotice {
    pub kind: SessionNoticeKind,
    pub severity: NoticeSeverity,
    pub at_ms: i64,
}

/// The session block of [`ClusterSnapshot`](crate::ClusterSnapshot), `Some`
/// whenever a session exists (plan §4.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterSessionState {
    /// 32 hex; equals `ride_id` only once the ride started.
    pub session_id: String,
    /// `None` before Start.
    pub ride_id: Option<String>,
    /// This device's role word (`main` | `mirrored` | `joining` | `lost` |
    /// `displayOnly`).
    pub role: SessionMemberRole,
    /// The committed session fence.
    pub fence: u64,
    pub quorum: ClusterSessionQuorum,
    pub members: Vec<ClusterSessionMember>,
    pub leases: Vec<ClusterSessionLease>,
    /// The drop rule (Q19/Q20): `true` while the overview states
    /// `reconnecting cluster`.
    pub reconnecting: bool,
    /// CLU-15: the session runs record-only — the ride started with no
    /// controllable trainer in the inventory (clock and recording run, no
    /// setpoint written). It clears when a trainer is published mid-ride.
    pub record_only: bool,
    /// The read-only `KNOWN` section (Q66 = b): every member's remembered
    /// device list, published for all members to see — names, roles and
    /// priority only, never a control affordance and never a score.
    pub known: Vec<ClusterSessionKnownDevice>,
    /// The newest notice, or `None`.
    pub notice: Option<ClusterSessionNotice>,
}

/// One remembered device a member publishes into the read-only `KNOWN`
/// section (Q66 = b, CLU-15): its name, its DEV-04 role word and its
/// per-metric source-priority rank. `remembered_devices` itself stays
/// device-local in the store; only this read-only view travels. No control
/// affordance and no score.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownDevice {
    pub device_id: String,
    pub name: String,
    /// The DEV-04 role word (`control` | `power` | `cadence` | `heart_rate` |
    /// `speed`).
    pub role: String,
    /// The 1-based rank in the per-metric source-priority list of the
    /// device's role (`None` for `control` and for a device the priority does
    /// not list).
    pub priority: Option<u32>,
}

/// One row of the read-only `KNOWN` section on every member (Q66 = b): a
/// remembered device of one member with the member that remembers it.
/// Names, roles and priority only — **no control and no score**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterSessionKnownDevice {
    pub device_id: String,
    pub name: String,
    pub role: String,
    pub priority: Option<u32>,
    /// The member whose remembered list this row comes from.
    pub remembered_by_device_id: String,
    pub remembered_by_device_name: String,
}

/// One peripheral this device holds a live link to, as the shell's cluster
/// lane publishes it every `INVENTORY_REFRESH_MS` into the inventory
/// (CLU-15): the peripheral identity, protocol, capability and the link
/// score 1–3 with the measurements behind it. A disconnected peripheral is
/// absent from the list and leaves the inventory (CLU-18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedPeripheral {
    pub peripheral_id: String,
    pub name: String,
    /// The peripheral kind word (`trainer` | `heart_rate` | `power` |
    /// `cadence`).
    pub kind: String,
    /// The link protocol word (`ble` | `ant` | `ftms_sim`, …).
    pub protocol: String,
    pub capability: PeripheralCapability,
    pub score: LinkScore,
    pub rssi_dbm: Option<i16>,
    pub rtt_p95_ms: Option<u32>,
    pub loss_permille: Option<u32>,
}

/// One live reading the owner proxies to every consumer (CLU-16): the metric
/// word, the value and the **owner's receipt timestamp**, naming the owner
/// device it was proxied through.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxiedReading {
    pub peripheral_id: String,
    /// The metric word (`heart_rate` | `power` | `cadence`).
    pub metric: String,
    /// The value in the metric's whole unit (bpm, W, rpm).
    pub value: i64,
    /// The owner's receipt timestamp (epoch milliseconds).
    pub owner_receipt_ms: i64,
    /// The device id of the owner the reading was proxied through.
    pub via_device_id: String,
}

/// One command a controller sends, routed to the owner, written by the owner
/// under its on-demand permit and acknowledged back (CLU-07, CLU-16,
/// CLU-17). `command_id` correlates the acknowledgement; `fence` is the
/// permit fence the controller expects — a stale fence is refused at the
/// owner's door.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionCommand {
    pub command_id: String,
    pub peripheral_id: String,
    /// The semantic action word (`set_target`, `set_mode`, `start`, `pause`,
    /// …), never a UI button id (CLU-08).
    pub action: String,
    /// An optional integer argument (e.g. the target in watts).
    pub value: Option<i64>,
    pub fence: u64,
    pub requested_at_ms: i64,
}

/// The acknowledgement of one routed command (CLU-16, CLU-07): the owner
/// wrote the command under its on-demand permit, or refused it at the owner's
/// door, and the verdict travels back to the controller. `command_id`
/// correlates it with the [`SessionCommand`] the controller sent; `at_ms` is
/// the owner's acknowledgement instant (epoch milliseconds).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionCommandAck {
    pub command_id: String,
    pub peripheral_id: String,
    pub owner_device_id: String,
    pub fence: u64,
    pub verdict: sb_domain::cluster_session::WriteVerdict,
    pub at_ms: i64,
}

/// The host-published ride position of one tick (CLU-08, CLU-09): the words
/// the host writes into the replicated document. Every field is plain data —
/// the ports stay free of sb-cluster and serde types.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ClusterRidePosition {
    /// The host's ride phase word (`running` | `paused` | `finished` | `discarded`).
    pub phase: String,
    /// The member whose shell runs the ride (the ride host).
    pub host_device_id: String,
    /// The ride's start instant (epoch milliseconds); 0 when unknown (older
    /// host, or a ride continued after a crash with no start instant).
    pub started_at_ms: i64,
    /// Elapsed ride time at the tick (milliseconds).
    pub elapsed_ms: i64,
    /// Remaining plan time at the tick (milliseconds; 0 on a free ride).
    pub remaining_ms: i64,
    /// Remaining time of the executing block at the tick (milliseconds; 0 on
    /// a free ride). Issue 699: the mirror notification's interval clock.
    pub block_remaining_ms: i64,
    /// The block being executed (the document's `interval_index`).
    pub interval_index: Option<u32>,
    /// The repeat index, when the plan has a repeat group.
    pub repeat_index: Option<u32>,
    /// The host-resolved effective target in watts; `None` in SIM without a
    /// reference.
    pub target_w: Option<u16>,
    /// `erg` | `sim`.
    pub control_mode: String,
    /// The scale in force (per cent of FTP).
    pub scale_percent: u16,
    /// The base FTP in watts.
    pub ftp_w: u16,
    /// The effective FTP in watts.
    pub effective_ftp_w: u16,
    /// The SIM gear 0..9; `None` in ERG.
    pub gear_level: Option<u8>,
    /// A free ride (no plan).
    pub free_ride: bool,
}

/// One one-shot action event as the replicated document holds it
/// (CLU-08, CLU-10): the unique id, the action word, the request instant and
/// the Main's applied mark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterRideEvent {
    pub id: String,
    pub action: sb_domain::cluster_session::SessionAction,
    pub requested_at_ms: i64,
    pub applied: bool,
}

/// One owner-published 1 Hz metric series of the replicated document
/// (CLU-08): the owner device, the peripheral and metric word, the samples and
/// the newest sample instant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterRideSample {
    pub device_id: String,
    pub peripheral_id: String,
    /// The metric word (`power` | `heart_rate` | `cadence`).
    pub metric: String,
    /// `(at_ms, value)` samples in the document's 120 s window, oldest first.
    pub samples: Vec<(i64, i64)>,
    pub at_ms: i64,
}

/// The plain read of the replicated session document (CLU-08, CLU-09): what
/// the cluster service exposes to the shell and the use case without leaking
/// the sb-cluster document type across the port.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ClusterRideRead {
    /// The document is live on this member (the Main or a joined mirror).
    pub joined: bool,
    /// The drop rule: a non-Main no longer hears the Main.
    pub reconnecting: bool,
    /// The session words (`phase`, `ride_id`, elapsed/remaining, legacy words…).
    pub session: std::collections::BTreeMap<String, String>,
    /// The adjusted plan id being executed.
    pub plan_id: Option<String>,
    /// The adjusted plan object JSON being executed.
    pub plan: Option<String>,
    /// The executing block's label (issue 699): parsed by `sb-cluster` from
    /// the plan JSON at the session's `interval_index`; `None` on a free ride
    /// or before a plan exists. No DTO change — the notification read only.
    pub block_label: Option<String>,
    /// The plain desired values (watts, mode, scale, gear).
    pub desired: std::collections::BTreeMap<String, String>,
    /// The event list in the Main's order.
    pub events: Vec<ClusterRideEvent>,
    /// The kept owner-published metric series.
    pub metrics: Vec<ClusterRideSample>,
    /// The Main's session sequence.
    pub seq: u64,
    /// The 1 Hz tick count.
    pub tick: u64,
    /// The Main's clock at its last write (epoch milliseconds).
    pub now_ms: Option<i64>,
}

/// The portable read of the session contract words, shared by the store,
/// the runtime and the DTO mapping (a round-trip proof of the §4.6 words).
pub fn session_contract_words() -> [&'static str; 5] {
    [
        SessionMemberRole::Main.word(),
        SessionMemberRole::Mirrored.word(),
        SessionMemberRole::Joining.word(),
        SessionMemberRole::Lost.word(),
        SessionMemberRole::DisplayOnly.word(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_member_roles_carry_the_contract_and_storage_words() {
        assert_eq!(
            session_contract_words(),
            ["main", "mirrored", "joining", "lost", "displayOnly"]
        );
        for role in SessionMemberRole::ALL {
            assert_eq!(SessionMemberRole::parse(role.word()), Some(role));
            assert_eq!(
                SessionMemberRole::parse_storage(role.storage_word()),
                Some(role)
            );
        }
        assert_eq!(SessionMemberRole::parse("display_only"), None);
        assert_eq!(
            SessionMemberRole::DisplayOnly.storage_word(),
            "display_only"
        );
        assert_eq!(SessionMemberRole::parse_storage("displayOnly"), None);
        assert_eq!(SessionMemberRole::parse("other"), None);
        assert_eq!(SessionMemberRole::parse_storage("other"), None);
        // CLU-13: a display-only member always reads `displayOnly`, every
        // other member its session role.
        assert_eq!(
            SessionMemberRole::from_parts(SessionRole::Main, MemberKind::DisplayOnly),
            SessionMemberRole::DisplayOnly
        );
        assert_eq!(
            SessionMemberRole::from_parts(SessionRole::Joining, MemberKind::Standard),
            SessionMemberRole::Joining
        );
        for (role, word) in [
            (SessionRole::Main, "main"),
            (SessionRole::Mirrored, "mirrored"),
            (SessionRole::Joining, "joining"),
            (SessionRole::Lost, "lost"),
        ] {
            assert_eq!(
                SessionMemberRole::from_parts(role, MemberKind::Standard).word(),
                word
            );
        }
    }

    #[test]
    fn the_session_phases_capability_states_and_notice_words_round_trip() {
        for phase in SessionPhase::ALL {
            assert_eq!(SessionPhase::parse(phase.word()), Some(phase));
        }
        assert_eq!(SessionPhase::Pre.word(), "pre");
        assert_eq!(SessionPhase::parse("ended"), None);
        for (capability, word) in [
            (PeripheralCapability::Control, "control"),
            (PeripheralCapability::Read, "read"),
        ] {
            assert_eq!(capability.word(), word);
            assert_eq!(PeripheralCapability::parse(word), Some(capability));
        }
        assert_eq!(PeripheralCapability::parse("write"), None);
        for state in PeripheralState::ALL {
            assert_eq!(PeripheralState::parse(state.word()), Some(state));
        }
        assert_eq!(PeripheralState::parse("pending"), None);
        let kinds: Vec<&str> = SessionNoticeKind::ALL
            .iter()
            .map(|kind| kind.word())
            .collect();
        assert_eq!(kinds.len(), 11);
        assert_eq!(
            SessionNoticeKind::parse("record_only"),
            Some(SessionNoticeKind::RecordOnly)
        );
        assert_eq!(
            SessionNoticeKind::parse("not_applied"),
            Some(SessionNoticeKind::NotApplied)
        );
        let mut unique = kinds.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), kinds.len(), "every notice word is distinct");
        assert_eq!(
            kinds[0], "role_change",
            "the DTO example word of §4.6 comes first"
        );
        for kind in SessionNoticeKind::ALL {
            assert_eq!(SessionNoticeKind::parse(kind.word()), Some(kind));
        }
        assert_eq!(SessionNoticeKind::parse("role change"), None);
        for (severity, word) in [
            (NoticeSeverity::Info, "info"),
            (NoticeSeverity::Warning, "warning"),
        ] {
            assert_eq!(severity.word(), word);
            assert_eq!(NoticeSeverity::parse(word), Some(severity));
        }
        assert_eq!(NoticeSeverity::parse("success"), None);
    }

    #[test]
    fn the_section_constant_re_exports_are_the_domain_values() {
        assert_eq!(SESSION_PROTO, sb_domain::SESSION_PROTO);
        assert_eq!(SESSION_CHUNK_RAW_BYTES, 1900);
        assert_eq!(SESSION_MAX_MESSAGE_BYTES, 1_048_576);
    }
}
