//! The replicated membership table, the quorum per N, the pair rule and the
//! session fence (CS-05; Cluster-Session plan §4.1/§4.3; CLU-03, CLU-06,
//! CLU-11, CLU-13).
//!
//! Everything here is synchronous and free of I/O: the table is a plain value
//! that the openraft state machine of [`crate::session::raft`] mutates from the
//! committed log entries, and the lane of [`crate::session`] derives the
//! published session state, the voter plan and the election facts from it.
//!
//! What the table is (CLU-03): one row per member with the replicated columns
//! (identity, kind, reach points) and one row per peripheral with the **owner**
//! and the **active permit** columns. Role and presence are *derived*, never
//! stored and never inferred from one another:
//!
//! * **role** — `main` for the device of the last committed leader-change
//!   entry (the fence holder), `mirrored` for the other members, `lost` for a
//!   member whose heartbeat is gone, `joining` for this device while its row is
//!   not in the table yet (CLU-13's `display only` is the row's kind, mapped to
//!   the contract word by `sb-ports`);
//! * **presence** — from the last heartbeat heard: `current` within one beat,
//!   `silent` after one missed beat, `lost` after three (`SESSION_HEARTBEAT_MS`
//!   = 500 ms, `SESSION_LOST_AFTER_BEATS` = 3, ≈ 1.5 s; CLU-11);
//! * **the session fence** — the log index of the committed leader-change
//!   entry: monotonic, one per election, issued by the same quorum as the
//!   permit fences (CLU-06, §8.7.1 rule 7).
//!
//! The **pair rule** (§8.7.2, Q14) is the [`voter_plan`]: at N = 2 the openraft
//! group has exactly one voter — the Main — and the Mirror is a non-voting
//! learner, so a sleeping Mirror never takes the quorum away and a lost Main
//! leaves nobody who could elect. From N = 3 every member is a voter and the
//! majority `floor(N/2) + 1` can elect a new Main.
//!
//! **Owner-loss fallback (Q22 = b, §8.7.1 rule 10):** [`fallback_holder`] is the
//! domain rule applied to the table — when the Main owns nothing and an owner
//! left, authority falls to the best remaining eligible owner, and the basis
//! [`LeaderBasis::OwnerLossFallback`] keeps that holder from being preempted
//! while it is healthy.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use sb_domain::cluster_session::{
    AuthorityBasis, ClusterDeviceId, ElectionCandidate, LinkScore, MemberKind, Presence, Quorum,
    Reach, SessionRole, owner_loss_fallback, presence_from_heartbeat, quorum_held,
};
use serde::{Deserialize, Serialize};

/// The reach points of the table's `reach_points` column back into the domain
/// `Reach` (`0, 1, 2, 4, 6`; any other value clamps to the next lower step).
pub fn reach_from_points(points: u8) -> Reach {
    match points {
        0 => Reach::UNMEASURED,
        1 => Reach::MARGINAL,
        2 | 3 => Reach::USABLE,
        4 | 5 => Reach::GOOD,
        _ => Reach::WIRED,
    }
}

/// One member row of the membership table (CLU-03). The role is derived from
/// the fence holder, the presence from the heartbeat; the replicated columns
/// are the identity, the kind (CLU-13's display-only member) and the reach
/// points the member published about its own link to the mesh.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemberRow {
    pub device_id: String,
    pub name: String,
    /// The platform contract word (`laptop` | `phone`).
    pub platform: String,
    /// CLU-13: a display-only member (no radio, owns nothing, holds no
    /// permit, counts toward quorum, reach-only weight).
    pub display_only: bool,
    /// The member's own reach points (0–6; 0 until measured, CS-07).
    pub reach_points: u8,
    pub joined_at_ms: i64,
}

impl MemberRow {
    /// The domain reach of the row (never shown, never in a view — NFR-55).
    pub fn reach(&self) -> Reach {
        reach_from_points(self.reach_points)
    }

    /// The member kind of the row (CLU-13).
    pub fn kind(&self) -> MemberKind {
        if self.display_only {
            MemberKind::DisplayOnly
        } else {
            MemberKind::Standard
        }
    }
}

/// How the fence holder came to hold the session fence (Q22 = b, §8.7.1
/// rule 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LeaderBasis {
    /// Won in the weight election at session start or after a failure.
    WeightElection,
    /// Gained through the owner-loss fallback: kept while the holder is
    /// healthy, so a returning owner does not preempt it.
    OwnerLossFallback,
}

impl LeaderBasis {
    /// The contract word (`weight_election` | `owner_loss_fallback`).
    pub fn word(self) -> &'static str {
        match self {
            LeaderBasis::WeightElection => "weight_election",
            LeaderBasis::OwnerLossFallback => "owner_loss_fallback",
        }
    }

    /// Parse a contract word; an unknown word is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "weight_election" => Some(LeaderBasis::WeightElection),
            "owner_loss_fallback" => Some(LeaderBasis::OwnerLossFallback),
            _ => None,
        }
    }

    /// The domain's own authority basis.
    pub fn domain(self) -> AuthorityBasis {
        match self {
            LeaderBasis::WeightElection => AuthorityBasis::WeightElection,
            LeaderBasis::OwnerLossFallback => AuthorityBasis::OwnerLossFallback,
        }
    }
}

/// The active on-demand permit of one peripheral row (CLU-07, §8.7.3 permit
/// table): the owner that holds it, its fence and the expiry from the Main's
/// replicated monotonic clock. `None` while nothing is written; the grant and
/// renewal entries that fill it land with CS-06.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermitRow {
    pub holder_device_id: String,
    pub fence: u64,
    pub expires_at_ms: i64,
}

/// One peripheral row of the inventory: the owner column and the active permit
/// column beside the link score and the measurements behind it (CLU-15,
/// CLU-19).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeripheralRow {
    pub peripheral_id: String,
    pub name: String,
    /// The peripheral kind word (`trainer` | `heart_rate` | `power` |
    /// `cadence`).
    pub kind: String,
    /// The link protocol word (`ble` | `ant` | `ftms_sim`, …).
    pub protocol: String,
    /// The capability word (`control` | `read`).
    pub capability: String,
    /// The owner: exactly one member per peripheral, the only writer.
    pub owner_device_id: String,
    /// The peripheral's link score 1–3 (the three bars, §8.7.1).
    pub score: u8,
    pub rssi_dbm: Option<i16>,
    pub rtt_p95_ms: Option<u32>,
    pub loss_permille: Option<u32>,
    pub active_permit: Option<PermitRow>,
}

impl PeripheralRow {
    /// The link score as the domain type (§8.7.1 1–3).
    pub fn link_score(&self) -> LinkScore {
        LinkScore::from_value(self.score).unwrap_or(LinkScore::ONE)
    }
}

/// One member that left the set cleanly (§8.7.2 rule 4, CLU-06): the set is
/// N − 1 afterwards, and the record of what it owned lets the Main see that an
/// owner left (the owner-loss fallback trigger of Q22 = b).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeftMember {
    /// How many peripherals the member owned when it left.
    pub owned_peripherals: u32,
}

/// One entry of the session log (the `D` of the openraft type config).
///
/// Only authority-bearing facts travel here (CLU-08: "a CRDT may carry the
/// plan and the metrics, never the write authority"): the membership rows, the
/// clean leave, the owner column of the inventory, the committed leader change
/// that is the session fence, the reach a member publishes and the one ride id
/// of the session. The plan, the metrics and the desired values arrive with
/// CS-09 in the `loro` document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionRequest {
    /// One key/value entry (CS-04's plumbing proof; the session document of
    /// CS-09 replaces the key/value state).
    Set { key: String, value: String },
    /// One member row entered the session (plan §4.8, CLU-03).
    Join {
        session_id: String,
        member: MemberRow,
    },
    /// A clean leave accepted by the quorum (§8.7.2 rule 4, CLU-06): the
    /// member leaves the set and its peripherals leave the inventory.
    Leave { device_id: String },
    /// The owner column of one peripheral (CLU-15): the owner claims it.
    Peripheral(PeripheralRow),
    /// A peripheral left the inventory (CLU-18): its row goes.
    PeripheralGone { peripheral_id: String },
    /// The committed leader change: its log index **is** the session fence
    /// (CLU-06, §8.7.1 rule 7).
    Leader {
        device_id: String,
        basis: LeaderBasis,
        at_ms: i64,
    },
    /// A member's own reach points (CLU-04; CS-07 publishes the measurement).
    Reach { device_id: String, points: u8 },
    /// The one ride id of the session, created at Start (CLU-08).
    Ride { ride_id: String },
}

impl fmt::Display for SessionRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SessionRequest::Set { key, value } => write!(f, "SessionSet({key}={value})"),
            SessionRequest::Join { member, .. } => write!(f, "SessionJoin({})", member.device_id),
            SessionRequest::Leave { device_id } => write!(f, "SessionLeave({device_id})"),
            SessionRequest::Peripheral(row) => {
                write!(
                    f,
                    "SessionPeripheral({}={})",
                    row.peripheral_id, row.owner_device_id
                )
            }
            SessionRequest::PeripheralGone { peripheral_id } => {
                write!(f, "SessionPeripheralGone({peripheral_id})")
            }
            SessionRequest::Leader {
                device_id, basis, ..
            } => write!(f, "SessionLeader({device_id}, {})", basis.word()),
            SessionRequest::Reach { device_id, points } => {
                write!(f, "SessionReach({device_id}={points})")
            }
            SessionRequest::Ride { ride_id } => write!(f, "SessionRide({ride_id})"),
        }
    }
}

/// The replicated membership table of one session (CLU-03): the members of the
/// set (`members`), the members that left cleanly (`left`), the peripheral
/// inventory rows with their owner and active permit, the one ride id and the
/// session fence with its holder.
///
/// `main_device_id == None` while no leader-change entry committed (or after
/// the fence holder left cleanly, when the next leader-change entry names the
/// new Main); `fence` never moves back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MembershipTable {
    pub session_id: String,
    pub ride_id: Option<String>,
    pub main_device_id: Option<String>,
    /// The session fence: the log index of the committed leader-change entry.
    pub fence: u64,
    /// How the fence holder came to the fence (Q22 = b).
    pub basis: Option<LeaderBasis>,
    pub members: BTreeMap<String, MemberRow>,
    pub peripherals: BTreeMap<String, PeripheralRow>,
    pub left: BTreeMap<String, LeftMember>,
}

impl MembershipTable {
    /// Apply one committed entry at log `index`; answers whether the table
    /// changed. `Set` is not a table entry (the key/value state of the state
    /// machine holds it) and answers `false`.
    pub fn apply(&mut self, index: u64, request: &SessionRequest) -> bool {
        match request {
            SessionRequest::Set { .. } => false,
            SessionRequest::Join { session_id, member } => {
                if self.session_id.is_empty() {
                    self.session_id = session_id.clone();
                }
                self.left.remove(&member.device_id);
                match self.members.get_mut(&member.device_id) {
                    Some(row) if row == member => false,
                    Some(row) => {
                        *row = member.clone();
                        true
                    }
                    None => {
                        self.members
                            .insert(member.device_id.clone(), member.clone());
                        true
                    }
                }
            }
            SessionRequest::Leave { device_id } => {
                let owned = self
                    .peripherals
                    .values()
                    .filter(|row| row.owner_device_id == *device_id)
                    .count() as u32;
                self.peripherals
                    .retain(|_, row| row.owner_device_id != *device_id);
                let was_member = self.members.remove(device_id);
                let was_left = self
                    .left
                    .insert(
                        device_id.clone(),
                        LeftMember {
                            owned_peripherals: owned,
                        },
                    )
                    .is_some();
                if self.main_device_id.as_deref() == Some(device_id.as_str()) {
                    self.main_device_id = None;
                }
                was_member.is_some() || !was_left
            }
            SessionRequest::Peripheral(row) => {
                self.peripherals
                    .insert(row.peripheral_id.clone(), row.clone());
                true
            }
            SessionRequest::PeripheralGone { peripheral_id } => {
                self.peripherals.remove(peripheral_id).is_some()
            }
            SessionRequest::Leader {
                device_id, basis, ..
            } => {
                self.main_device_id = Some(device_id.clone());
                self.basis = Some(*basis);
                self.fence = index;
                true
            }
            SessionRequest::Reach { device_id, points } => match self.members.get_mut(device_id) {
                Some(row) if row.reach_points != *points => {
                    row.reach_points = *points;
                    true
                }
                _ => false,
            },
            SessionRequest::Ride { ride_id } => {
                let changed = self.ride_id.as_deref() != Some(ride_id.as_str());
                self.ride_id = Some(ride_id.clone());
                changed
            }
        }
    }

    /// The number of devices in the set: N (§8.7.2). A clean leave shrinks it;
    /// a crash never does.
    pub fn member_count(&self) -> u32 {
        self.members.len() as u32
    }

    /// The peripheral kinds (or ids) `device_id` owns: the inventory column.
    pub fn owns(&self, device_id: &str) -> Vec<String> {
        self.peripherals
            .values()
            .filter(|row| row.owner_device_id == device_id)
            .map(|row| row.kind.clone())
            .collect()
    }

    /// Does `device_id` own at least one peripheral?
    pub fn owns_any(&self, device_id: &str) -> bool {
        self.peripherals
            .values()
            .any(|row| row.owner_device_id == device_id)
    }

    /// Did a member that owned at least one peripheral leave cleanly? The
    /// owner-loss fallback trigger of Q22 = b (§8.7.1 rule 10).
    pub fn an_owner_left(&self) -> bool {
        self.left.values().any(|left| left.owned_peripherals > 0)
    }
}

/// One member as the session shows it (CLU-03, CLU-19): the derived role and
/// presence beside the row's identity, kind and owned peripherals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberView {
    pub device_id: String,
    pub name: String,
    pub platform: String,
    pub role: SessionRole,
    pub presence: Presence,
    /// The peripheral kinds the member owns.
    pub owns: Vec<String>,
    pub display_only: bool,
}

/// What one member derives from the table on every tick: its own role, the
/// fence holder, the session fence, the quorum of N and one row per member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MembershipView {
    pub own_role: SessionRole,
    pub main_device_id: Option<String>,
    pub fence: u64,
    pub quorum: Quorum,
    /// Whether a quorum is held right now (§8.7.2 per-N table).
    pub held: bool,
    /// Members whose heartbeat is not lost (this device always counts while
    /// its lane runs).
    pub alive: u32,
    pub members: Vec<MemberView>,
}

/// The presence of one member as this device sees it: its own presence is
/// `current` while the lane runs, every other member's comes from the last
/// heartbeat heard (`presence_from_heartbeat`, CLU-11).
pub fn presence_of(
    device_id: &str,
    own_device: &str,
    last_heard: &BTreeMap<String, i64>,
    at_ms: i64,
) -> Presence {
    if device_id == own_device {
        return Presence::Current;
    }
    presence_from_heartbeat(last_heard.get(device_id).copied(), at_ms)
}

/// The derived session view of the table at `at_ms` (lane-relative
/// milliseconds): the quorum per N, the fence holder, the role and presence of
/// every member and this device's own role.
pub fn view(
    table: &MembershipTable,
    own_device: &str,
    last_heard: &BTreeMap<String, i64>,
    at_ms: i64,
) -> MembershipView {
    let mut members: Vec<MemberView> = table
        .members
        .values()
        .map(|row| {
            let presence = presence_of(&row.device_id, own_device, last_heard, at_ms);
            let main = table.main_device_id.as_deref() == Some(row.device_id.as_str());
            let role = match presence {
                Presence::Lost => SessionRole::Lost,
                _ if main => SessionRole::Main,
                _ => SessionRole::Mirrored,
            };
            MemberView {
                device_id: row.device_id.clone(),
                name: row.name.clone(),
                platform: row.platform.clone(),
                role,
                presence,
                owns: table.owns(&row.device_id),
                display_only: row.display_only,
            }
        })
        .collect();
    members.sort_by(|a, b| a.device_id.cmp(&b.device_id));
    let alive = members
        .iter()
        .filter(|member| member.presence != Presence::Lost)
        .count() as u32;
    let members_total = table.member_count();
    let main_device_id = table
        .main_device_id
        .clone()
        .filter(|main| table.members.contains_key(main));
    let main_alive = main_device_id
        .as_deref()
        .is_some_and(|main| presence_of(main, own_device, last_heard, at_ms) != Presence::Lost);
    let own_role = match members.iter().find(|member| member.device_id == own_device) {
        Some(member) => member.role,
        None => SessionRole::Joining,
    };
    MembershipView {
        own_role,
        main_device_id,
        fence: table.fence,
        quorum: Quorum::of(members_total),
        held: quorum_held(members_total, alive, main_alive),
        alive,
        members,
    }
}

/// The openraft voter/learner plan of the table (CLU-06, plan §3): N = 2 is
/// the **pair rule** — one voter (the Main) and the other member a non-voting
/// learner; N = 1 is the single device; from N = 3 every member is a voter, so
/// the majority `floor(N/2) + 1` can elect a new Main.
///
/// The single voter at N ≤ 2 is the fence holder while there is one, otherwise
/// the smallest live member (before the first leader-change entry: the creator
/// of the group, plan §4.8).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VoterPlan {
    pub voters: BTreeSet<u64>,
    pub learners: BTreeSet<u64>,
}

impl VoterPlan {
    /// Every node of the plan, voters and learners together.
    pub fn nodes(&self) -> BTreeSet<u64> {
        self.voters.union(&self.learners).copied().collect()
    }
}

/// The voter plan of the table with the given node ids and live members.
pub fn voter_plan(
    table: &MembershipTable,
    live: &BTreeSet<String>,
    node_of: impl Fn(&str) -> u64,
) -> VoterPlan {
    let ids: Vec<&String> = table.members.keys().collect();
    let mut plan = VoterPlan::default();
    if ids.is_empty() {
        return plan;
    }
    if ids.len() >= 3 {
        plan.voters = ids.iter().map(|id| node_of(id)).collect();
        return plan;
    }
    let main = table
        .main_device_id
        .as_deref()
        .filter(|main| table.members.contains_key(*main))
        .map(str::to_string)
        .or_else(|| {
            ids.iter()
                .find(|id| live.contains(id.as_str()))
                .map(|id| (*id).clone())
        })
        .unwrap_or_else(|| ids[0].clone());
    for id in &ids {
        let node = node_of(id);
        if id.as_str() == main {
            plan.voters.insert(node);
        } else {
            plan.learners.insert(node);
        }
    }
    plan
}

/// The election candidates of the table (§8.7.1, CLU-04/CLU-11): every member
/// besides `exclude` with its reach points and the link scores of the
/// peripherals it owns. The weight is computed by the domain type and never
/// leaves this crate.
pub fn candidates(table: &MembershipTable, exclude: &str) -> Vec<ElectionCandidate> {
    table
        .members
        .values()
        .filter(|row| row.device_id != exclude)
        .map(|row| {
            let owned: Vec<LinkScore> = table
                .peripherals
                .values()
                .filter(|peripheral| peripheral.owner_device_id == row.device_id)
                .map(PeripheralRow::link_score)
                .collect();
            ElectionCandidate {
                device_id: ClusterDeviceId::new(row.device_id.clone()),
                reach: row.reach(),
                published_peripherals: owned.len() as u32,
                owned_scores: owned,
                peripheral_rtt_p95_ms: table
                    .peripherals
                    .values()
                    .filter(|peripheral| peripheral.owner_device_id == row.device_id)
                    .filter_map(|peripheral| peripheral.rtt_p95_ms)
                    .min(),
            }
        })
        .collect()
}

/// §8.7.1 rule 10 / Q22 = b: the member authority falls to when the Main owns
/// nothing and an owner left — the best remaining **eligible** owner. `None`
/// when no fallback applies: the Main owns a peripheral itself, or no
/// remaining member owns one (then the ordinary rule holds and the Main keeps
/// the fence).
pub fn fallback_holder(table: &MembershipTable, main_device_id: &str) -> Option<String> {
    let candidates = candidates(table, main_device_id);
    owner_loss_fallback(&candidates, !table.owns_any(main_device_id))
        .map(|candidate| candidate.device_id.as_str().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_domain::cluster_session::{SESSION_HEARTBEAT_MS, SESSION_LOST_AFTER_BEATS};

    fn row(id: &str, name: &str, platform: &str) -> MemberRow {
        MemberRow {
            device_id: id.to_string(),
            name: name.to_string(),
            platform: platform.to_string(),
            display_only: false,
            reach_points: Reach::GOOD.points(),
            joined_at_ms: 10,
        }
    }

    fn peripheral(id: &str, kind: &str, owner: &str, score: u8) -> PeripheralRow {
        PeripheralRow {
            peripheral_id: id.to_string(),
            name: format!("{kind} {id}"),
            kind: kind.to_string(),
            protocol: "ble".to_string(),
            capability: "control".to_string(),
            owner_device_id: owner.to_string(),
            score,
            rssi_dbm: Some(-52),
            rtt_p95_ms: Some(18),
            loss_permille: Some(2),
            active_permit: None,
        }
    }

    fn join(session_id: &str, member: MemberRow) -> SessionRequest {
        SessionRequest::Join {
            session_id: session_id.to_string(),
            member,
        }
    }

    fn leader(device_id: &str, basis: LeaderBasis) -> SessionRequest {
        SessionRequest::Leader {
            device_id: device_id.to_string(),
            basis,
            at_ms: 20,
        }
    }

    fn table_with(members: &[(&str, &str)]) -> MembershipTable {
        let mut table = MembershipTable::default();
        for (index, (id, name)) in members.iter().enumerate() {
            table.apply(index as u64 + 1, &join("b41c", row(id, name, "laptop")));
        }
        table
    }

    const A: &str = "0000000000000000000000000000000a";
    const B: &str = "0000000000000000000000000000000b";
    const C: &str = "0000000000000000000000000000000c";
    const D: &str = "0000000000000000000000000000000d";

    #[test]
    fn clu03_the_join_entry_lands_the_row_the_session_id_and_the_kind() {
        let mut table = MembershipTable::default();
        let mut display = row(B, "TV", "laptop");
        display.display_only = true;
        assert!(table.apply(1, &join("b41c", row(A, "LP-XPS 15", "laptop"))));
        assert!(table.apply(2, &join("cafe", display.clone())));
        assert_eq!(table.session_id, "b41c", "the first join names the session");
        assert_eq!(table.member_count(), 2);
        assert_eq!(table.members[B].kind(), MemberKind::DisplayOnly);
        assert_eq!(table.members[A].kind(), MemberKind::Standard);
        assert_eq!(table.members[A].reach().points(), Reach::GOOD.points());
        assert!(
            !table.apply(3, &join("b41c", row(A, "LP-XPS 15", "laptop"))),
            "a repeated row changes nothing"
        );
        let renamed = row(A, "LP-XPS 16", "laptop");
        assert!(table.apply(4, &join("b41c", renamed)));
        assert_eq!(table.members[A].name, "LP-XPS 16");
    }

    #[test]
    fn clu03_the_reach_points_map_onto_the_domain_reach_steps() {
        assert_eq!(reach_from_points(0), Reach::UNMEASURED);
        assert_eq!(reach_from_points(1), Reach::MARGINAL);
        assert_eq!(reach_from_points(2), Reach::USABLE);
        assert_eq!(reach_from_points(3), Reach::USABLE);
        assert_eq!(reach_from_points(4), Reach::GOOD);
        assert_eq!(reach_from_points(5), Reach::GOOD);
        assert_eq!(reach_from_points(6), Reach::WIRED);
        assert_eq!(reach_from_points(9), Reach::WIRED);
    }

    #[test]
    fn clu06_the_fence_is_the_log_index_of_the_committed_leader_change_entry() {
        let mut table = table_with(&[(A, "LP-XPS 15"), (B, "Pixel 8")]);
        assert_eq!(table.fence, 0);
        assert_eq!(table.main_device_id, None);
        assert!(table.apply(3, &leader(A, LeaderBasis::WeightElection)));
        assert_eq!(table.fence, 3);
        assert_eq!(table.main_device_id.as_deref(), Some(A));
        assert_eq!(table.basis, Some(LeaderBasis::WeightElection));
        // A later election moves the fence to its own index, never back.
        assert!(table.apply(7, &leader(B, LeaderBasis::WeightElection)));
        assert_eq!(table.fence, 7);
        assert_eq!(table.main_device_id.as_deref(), Some(B));
        assert_eq!(
            LeaderBasis::parse(LeaderBasis::OwnerLossFallback.word()),
            Some(LeaderBasis::OwnerLossFallback)
        );
        assert_eq!(LeaderBasis::parse("other"), None);
        assert_eq!(LeaderBasis::WeightElection.word(), "weight_election");
        assert_eq!(
            LeaderBasis::OwnerLossFallback.domain(),
            AuthorityBasis::OwnerLossFallback
        );
    }

    #[test]
    fn clu03_role_and_presence_are_derived_and_never_inferred_from_one_another() {
        let mut table = table_with(&[(A, "LP-XPS 15"), (B, "Pixel 8")]);
        table.apply(3, &leader(A, LeaderBasis::WeightElection));
        let mut heard = BTreeMap::new();
        heard.insert(A.to_string(), 0i64);
        heard.insert(B.to_string(), 0i64);
        // both current: the fence holder is Main, the other Mirrored
        let current = view(&table, B, &heard, 100);
        assert_eq!(current.own_role, SessionRole::Mirrored);
        assert_eq!(current.members[0].role, SessionRole::Main);
        assert_eq!(current.members[0].presence, Presence::Current);
        assert!(current.held);
        assert_eq!(current.quorum.members, 2);
        assert_eq!(current.quorum.quorum, 1);
        assert!(current.quorum.pair);
        // one missed beat: silent, not lost yet (500 ms beat, 3 beats lost)
        let silent = view(&table, A, &heard, SESSION_HEARTBEAT_MS + 1);
        assert_eq!(silent.members[1].presence, Presence::Silent);
        assert_eq!(silent.members[1].role, SessionRole::Mirrored);
        assert_eq!(silent.alive, 2);
        // three missed beats: lost, the role of the lost row reads `lost`
        let lost = view(
            &table,
            A,
            &heard,
            i64::from(SESSION_LOST_AFTER_BEATS) * SESSION_HEARTBEAT_MS,
        );
        assert_eq!(lost.members[1].presence, Presence::Lost);
        assert_eq!(lost.members[1].role, SessionRole::Lost);
        assert_eq!(lost.alive, 1);
        assert!(lost.held, "the pair rule: the Main alone holds the quorum");
    }

    #[test]
    fn clu06_the_pair_rule_holds_while_the_main_lives_and_loses_it_when_the_main_is_lost() {
        let mut table = table_with(&[(A, "LP-XPS 15"), (B, "Pixel 8")]);
        table.apply(3, &leader(A, LeaderBasis::WeightElection));
        let mut heard = BTreeMap::new();
        heard.insert(A.to_string(), 0i64);
        heard.insert(B.to_string(), 0i64);
        let lost_after = i64::from(SESSION_LOST_AFTER_BEATS) * SESSION_HEARTBEAT_MS;
        // the Mirror sleeps: the Main keeps the quorum and stays Main
        let mirror_gone = view(&table, A, &heard, lost_after);
        assert!(
            mirror_gone.held,
            "a sleeping Mirror never takes the quorum away"
        );
        assert_eq!(mirror_gone.main_device_id.as_deref(), Some(A));
        assert_eq!(mirror_gone.own_role, SessionRole::Main);
        // the Main is lost: the survivor has no quorum (nothing can be granted)
        let main_gone = view(&table, B, &heard, lost_after);
        assert!(!main_gone.held, "a lost Main at N = 2 leaves no quorum");
        assert_eq!(main_gone.main_device_id.as_deref(), Some(A));
        assert_eq!(main_gone.own_role, SessionRole::Mirrored);
    }

    #[test]
    fn clu06_quorum_per_n_from_three_is_the_majority_and_the_majority_elects() {
        let lost_after = i64::from(SESSION_LOST_AFTER_BEATS) * SESSION_HEARTBEAT_MS;
        // N = 3: quorum 2. One device drops: the remaining two keep writing.
        let mut three = table_with(&[(A, "LP-XPS 15"), (B, "Pixel 8"), (C, "Pixel 9")]);
        three.apply(4, &leader(A, LeaderBasis::WeightElection));
        let mut heard = BTreeMap::new();
        heard.insert(A.to_string(), 0i64);
        heard.insert(B.to_string(), 0i64);
        let all_three = view(&three, C, &heard, 100);
        assert_eq!(all_three.quorum.members, 3);
        assert_eq!(all_three.quorum.quorum, 2);
        assert!(!all_three.quorum.pair);
        assert!(all_three.held);
        assert_eq!(all_three.alive, 3);
        // B is gone: C (own) and A are current → 2 of 3 → quorum held
        let recent = lost_after - 100;
        let one_gone = view(
            &three,
            C,
            &BTreeMap::from([(A.to_string(), recent)]),
            lost_after,
        );
        assert_eq!(one_gone.alive, 2);
        assert!(one_gone.held, "two of three keep the quorum");
        // the Main is the one that dropped: quorum still held, the fence holder reads lost
        let main_gone = view(
            &three,
            C,
            &BTreeMap::from([(B.to_string(), recent)]),
            lost_after,
        );
        assert!(main_gone.held);
        assert_eq!(main_gone.main_device_id.as_deref(), Some(A));
        assert_eq!(main_gone.members[0].role, SessionRole::Lost);
        // two devices drop at N = 3: nobody left to keep the quorum
        let two_gone = view(&three, C, &BTreeMap::new(), lost_after);
        assert_eq!(two_gone.alive, 1);
        assert!(!two_gone.held, "one of three is not a majority");
        assert_eq!(two_gone.own_role, SessionRole::Mirrored);
        // N = 4: quorum 3; two of four alive is not a majority
        let mut four = table_with(&[(A, "LP-XPS 15"), (B, "Pixel 8"), (C, "Pixel 9"), (D, "TV")]);
        four.apply(5, &leader(A, LeaderBasis::WeightElection));
        let two_of_four = view(
            &four,
            C,
            &BTreeMap::from([(D.to_string(), recent)]),
            lost_after,
        );
        assert_eq!(two_of_four.quorum.members, 4);
        assert_eq!(two_of_four.quorum.quorum, 3);
        assert_eq!(two_of_four.alive, 2);
        assert!(!two_of_four.held);
        let three_of_four = view(
            &four,
            C,
            &BTreeMap::from([(A.to_string(), recent), (D.to_string(), recent)]),
            lost_after,
        );
        assert_eq!(three_of_four.alive, 3);
        assert!(three_of_four.held, "three of four is the majority");
    }

    #[test]
    fn clu03_a_device_with_no_row_yet_reads_joining() {
        let table = table_with(&[(A, "LP-XPS 15")]);
        let derived = view(&table, C, &BTreeMap::new(), 10);
        assert_eq!(derived.own_role, SessionRole::Joining);
        assert_eq!(derived.members.len(), 1);
        let empty = view(&MembershipTable::default(), C, &BTreeMap::new(), 10);
        assert_eq!(empty.own_role, SessionRole::Joining);
        assert!(!empty.held);
        assert_eq!(empty.quorum.members, 0);
    }

    #[test]
    fn clu06_the_pair_rule_is_one_voter_and_a_learner_mirror() {
        let node_of = |id: &str| session_node(id);
        let live = BTreeSet::from([A.to_string(), B.to_string()]);
        // N = 1: the single device is the voter
        let one = table_with(&[(A, "LP-XPS 15")]);
        let plan = voter_plan(&one, &live, node_of);
        assert_eq!(plan.voters, BTreeSet::from([node_of(A)]));
        assert!(plan.learners.is_empty());
        // N = 2: one voter (the fence holder) and one learner
        let mut two = table_with(&[(A, "LP-XPS 15"), (B, "Pixel 8")]);
        let plan = voter_plan(&two, &live, node_of);
        assert_eq!(plan.voters, BTreeSet::from([node_of(A)]));
        assert_eq!(plan.learners, BTreeSet::from([node_of(B)]));
        // the fence holder is the voter even when it is the larger id
        two.apply(3, &leader(B, LeaderBasis::WeightElection));
        let plan = voter_plan(&two, &live, node_of);
        assert_eq!(plan.voters, BTreeSet::from([node_of(B)]));
        assert_eq!(plan.learners, BTreeSet::from([node_of(A)]));
        assert_eq!(plan.nodes().len(), 2);
        // the fence holder gone (e.g. it left): the smallest live member is the voter
        let mut two_left = two.clone();
        two_left.apply(
            4,
            &SessionRequest::Leave {
                device_id: B.to_string(),
            },
        );
        let plan = voter_plan(&two_left, &live, node_of);
        assert_eq!(plan.voters, BTreeSet::from([node_of(A)]));
        assert!(plan.learners.is_empty(), "N = 1 has no learner");
        // N = 3 and N = 4: every member is a voter (majority elects)
        let three = table_with(&[(A, "LP-XPS 15"), (B, "Pixel 8"), (C, "Pixel 9")]);
        let plan = voter_plan(&three, &live, node_of);
        assert_eq!(plan.voters.len(), 3);
        assert!(plan.learners.is_empty());
        let four = table_with(&[(A, "a"), (B, "b"), (C, "c"), (D, "d")]);
        let plan = voter_plan(&four, &live, node_of);
        assert_eq!(plan.voters.len(), 4);
        assert!(
            voter_plan(&MembershipTable::default(), &live, node_of)
                .voters
                .is_empty()
        );
    }

    #[test]
    fn clu06_a_clean_leave_shrinks_n_and_takes_the_owned_rows_with_it() {
        let mut table = table_with(&[(A, "LP-XPS 15"), (B, "Pixel 8"), (C, "Pixel 9")]);
        table.apply(4, &leader(A, LeaderBasis::WeightElection));
        table.apply(
            5,
            &SessionRequest::Peripheral(peripheral("t1", "trainer", B, 3)),
        );
        table.apply(
            6,
            &SessionRequest::Peripheral(peripheral("h1", "heart_rate", C, 3)),
        );
        assert!(table.owns_any(B));
        assert_eq!(table.owns(B), vec!["trainer".to_string()]);
        assert!(!table.an_owner_left());
        // B leaves cleanly: N = 3 → 2, its peripheral row leaves with it
        assert!(table.apply(
            7,
            &SessionRequest::Leave {
                device_id: B.to_string(),
            }
        ));
        assert_eq!(table.member_count(), 2);
        assert!(!table.owns_any(B));
        assert_eq!(table.peripherals.len(), 1);
        assert_eq!(table.left[B].owned_peripherals, 1);
        assert!(table.an_owner_left());
        assert_eq!(
            table.main_device_id.as_deref(),
            Some(A),
            "the leaver was not the Main"
        );
        // the Main leaves cleanly: its fence holder column clears, the fence stays
        assert!(table.apply(
            8,
            &SessionRequest::Leave {
                device_id: A.to_string(),
            }
        ));
        assert_eq!(table.member_count(), 1);
        assert_eq!(table.main_device_id, None);
        assert_eq!(table.fence, 4, "the fence never moves back");
        // a member that rejoins leaves the `left` list
        assert!(table.apply(9, &join("b41c", row(B, "Pixel 8", "phone"))));
        assert!(!table.left.contains_key(B));
        assert_eq!(table.member_count(), 2);
        // a repeated leave of a member that is not in the set still answers changed once
        assert!(table.apply(
            10,
            &SessionRequest::Leave {
                device_id: C.to_string(),
            }
        ));
        assert!(!table.apply(
            11,
            &SessionRequest::Leave {
                device_id: C.to_string(),
            }
        ));
    }

    #[test]
    fn clu15_the_inventory_rows_carry_owner_permit_measurements_and_the_ride_id() {
        let mut table = table_with(&[(A, "LP-XPS 15"), (B, "Pixel 8")]);
        let mut trainer = peripheral("t1", "trainer", B, 3);
        trainer.active_permit = Some(PermitRow {
            holder_device_id: B.to_string(),
            fence: 9,
            expires_at_ms: 3_000,
        });
        assert!(table.apply(3, &SessionRequest::Peripheral(trainer)));
        let stored = table.peripherals["t1"].clone();
        assert_eq!(stored.owner_device_id, B);
        assert_eq!(stored.link_score().value(), 3);
        assert_eq!(stored.active_permit.as_ref().map(|p| p.fence), Some(9));
        assert_eq!(stored.rssi_dbm, Some(-52));
        assert!(table.apply(
            4,
            &SessionRequest::PeripheralGone {
                peripheral_id: "t1".to_string(),
            }
        ));
        assert!(table.peripherals.is_empty());
        assert!(!table.apply(
            5,
            &SessionRequest::PeripheralGone {
                peripheral_id: "t1".to_string(),
            }
        ));
        // an unknown score reads as the lowest link score, never a panic
        let mut odd = peripheral("t2", "power", A, 9);
        odd.score = 0;
        table.apply(6, &SessionRequest::Peripheral(odd));
        assert_eq!(table.peripherals["t2"].link_score().value(), 1);
        // the ride id is one value and a repeat is no change
        assert!(table.apply(
            7,
            &SessionRequest::Ride {
                ride_id: "8f3c".to_string(),
            }
        ));
        assert_eq!(table.ride_id.as_deref(), Some("8f3c"));
        assert!(!table.apply(
            8,
            &SessionRequest::Ride {
                ride_id: "8f3c".to_string(),
            }
        ));
    }

    #[test]
    fn clu04_a_members_reach_points_are_its_own_column() {
        let mut table = table_with(&[(A, "LP-XPS 15"), (B, "Pixel 8")]);
        assert!(
            !table.apply(
                3,
                &SessionRequest::Reach {
                    device_id: A.to_string(),
                    points: Reach::GOOD.points(),
                }
            ),
            "the join already carried the same reach"
        );
        assert!(table.apply(
            4,
            &SessionRequest::Reach {
                device_id: A.to_string(),
                points: Reach::USABLE.points(),
            }
        ));
        assert_eq!(table.members[A].reach(), Reach::USABLE);
        assert!(!table.apply(
            5,
            &SessionRequest::Reach {
                device_id: "unknown".to_string(),
                points: 2,
            }
        ));
        // a key/value entry is not a table entry
        assert!(!table.apply(
            6,
            &SessionRequest::Set {
                key: "plan".to_string(),
                value: "ride".to_string(),
            }
        ));
    }

    #[test]
    fn clu11_q22_b_the_owner_loss_fallback_picks_the_best_remaining_owner() {
        // the Main (A) owns nothing; B owns the trainer; C owns the strap
        let mut table = table_with(&[(A, "TV"), (B, "LP-XPS 15"), (C, "Pixel 8")]);
        table.apply(4, &leader(A, LeaderBasis::WeightElection));
        table.apply(
            5,
            &SessionRequest::Peripheral(peripheral("t1", "trainer", B, 3)),
        );
        table.apply(
            6,
            &SessionRequest::Peripheral(peripheral("h1", "heart_rate", C, 2)),
        );
        assert_eq!(
            fallback_holder(&table, A).as_deref(),
            Some(B),
            "the higher owned link score wins"
        );
        // the Main owns a peripheral itself: no fallback
        let mut owning = table.clone();
        owning.apply(
            7,
            &SessionRequest::Peripheral(peripheral("p1", "power", A, 1)),
        );
        assert_eq!(fallback_holder(&owning, A), None);
        // B leaves: the best remaining owner is C
        table.apply(
            8,
            &SessionRequest::Leave {
                device_id: B.to_string(),
            },
        );
        assert_eq!(fallback_holder(&table, A).as_deref(), Some(C));
        // an owner with reach 1 is not eligible: no eligible owner left
        table.apply(
            9,
            &SessionRequest::Reach {
                device_id: C.to_string(),
                points: Reach::MARGINAL.points(),
            },
        );
        assert_eq!(
            fallback_holder(&table, A),
            None,
            "an ineligible owner cannot take the fence"
        );
        // a display-only member owns nothing and is never the fallback
        let candidates = candidates(&table, A);
        assert_eq!(candidates.len(), 1);
        assert!(!candidates[0].eligible());
        // the displayed text of every entry is stable (the log lines name the entry)
        let texts: Vec<String> = [
            SessionRequest::Set {
                key: "plan".to_string(),
                value: "ride".to_string(),
            },
            join("b41c", row(A, "LP-XPS 15", "laptop")),
            SessionRequest::Leave {
                device_id: A.to_string(),
            },
            SessionRequest::Peripheral(peripheral("t1", "trainer", A, 3)),
            SessionRequest::PeripheralGone {
                peripheral_id: "t1".to_string(),
            },
            leader(A, LeaderBasis::WeightElection),
            SessionRequest::Reach {
                device_id: A.to_string(),
                points: 4,
            },
            SessionRequest::Ride {
                ride_id: "8f3c".to_string(),
            },
        ]
        .iter()
        .map(ToString::to_string)
        .collect();
        assert!(texts[0].starts_with("SessionSet(plan=ride)"));
        assert!(texts[1].starts_with("SessionJoin("));
        assert!(texts[2].starts_with("SessionLeave("));
        assert!(texts[3].starts_with("SessionPeripheral("));
        assert!(texts[4].starts_with("SessionPeripheralGone("));
        assert!(texts[5].starts_with("SessionLeader("));
        assert!(texts[6].starts_with("SessionReach("));
        assert!(texts[7].starts_with("SessionRide("));
    }

    fn session_node(id: &str) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in id.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x1000_0000_01b3);
        }
        if hash == 0 { 1 } else { hash }
    }
}
