//! The replicated session document (CLU-08, CLU-09, CLU-10; Cluster-Session
//! plan §4.6 / §6 CS-09): one `loro` document per session.
//!
//! What the document carries (§8.7.4, CLU-08):
//!
//! * the **session state** — the words the Main writes (`phase`, `ride_id`,
//!   `elapsed_ms`, `remaining_ms`, `interval_index`, `repeat_index`, `seq`,
//!   `tick`, `now_ms`, `last_action`, `applied_events`) in the `session` map;
//! * the **adjusted plan object** being executed (not the template) in `plan`;
//! * **settings**, **athlete values** and the **plain desired values**
//!   (watts, mode, scale, gear) as last-writer-wins records in the `writes`
//!   list — PLT-17: last writer wins per key on `updated_at`, the Main's
//!   sequence ordering an exact tie. The records are appended to a list and
//!   the winner is derived, so two concurrent writes converge on every member
//!   to the same value whichever order the updates arrive in;
//! * the **event list** — one shape: semantic action word, unique id,
//!   `requested at`, the Main's `applied` mark — in the `events` map keyed by
//!   the unique id, so a submission is deduplicated by id, the Main orders the
//!   pending events by `(requested_at, id)` and applies each exactly once, and
//!   a re-sync (a snapshot into a fresh document) never applies one twice;
//! * the **owner-published keys** — the peripheral inventory row with its
//!   score (`published` map, one key per `(device, peripheral)`) and the 1 Hz
//!   metric series (`metrics` map, one series per `(device, peripheral,
//!   metric)`, trimmed to the last 120 s, `SNAPSHOT_METRICS_MS`).
//!
//! Authority-bearing facts (roles, fences, permits) are **never** in this
//! document — they are Raft log entries (§13.2: "a CRDT may carry the plan and
//! the metrics, never the write authority").
//!
//! The **drop rule** (Q19/Q20, [`DropRule`]) is applied when a view is built:
//! a non-Main drops every foreign value while it no longer receives document
//! updates from the Main (`reconnecting cluster`), and the Main drops a value
//! whose owner stopped refreshing it for [`DROP_AFTER_MS`] (three 1 Hz
//! refreshes). The document itself keeps the last value: when the Main (or the
//! owner) is back, the next update brings the value back — that is the resync
//! through `loro`.
//!
//! The **late joiner** takes one atomic snapshot: [`SessionDocument::from_snapshot`]
//! builds a fresh document from the bytes and answers an error on a truncated
//! or corrupted one (loro verifies the blob's checksum), so a joiner never
//! merges half a session; the lane discards the bytes and asks again.

use std::collections::BTreeMap;
use std::fmt;

use loro::{ExportMode, LoroDoc, LoroMap, LoroValue, ValueOrContainer, VersionVector};
use sb_domain::cluster_session::{
    ApplyOutcome, INVENTORY_REFRESH_MS, SNAPSHOT_METRICS_MS, SessionAction, SessionEvent,
    SubmitOutcome,
};
use serde::{Deserialize, Serialize};

/// The stale window of the drop rule (Q19/Q20): three 1 Hz inventory beats
/// without a refresh and a published value is dropped from the view.
pub const DROP_AFTER_MS: i64 = 3 * INVENTORY_REFRESH_MS;

/// The last-writer-wins sections of the document (PLT-17).
pub const SECTION_SETTINGS: &str = "settings";
pub const SECTION_ATHLETE: &str = "athlete";
pub const SECTION_DESIRED: &str = "desired";

/// The session-state words: `phase`, `ride_id`, `seq`, `tick`, `now_ms`,
/// `last_action` and `applied_events` come from the Main, while the ride
/// position words (`elapsed_ms`, `remaining_ms`, `block_remaining_ms`,
/// `interval_index`,
/// `repeat_index`, `target_w`, `control_mode`, `scale_percent`, `ftp_w`,
/// `effective_ftp_w`, `gear_level`, `free_ride`, `host`) come from the ride
/// host's position publisher — one writer per key.
pub const KEY_PHASE: &str = "phase";
pub const KEY_RIDE_ID: &str = "ride_id";
pub const KEY_SESSION_ID: &str = "session_id";
pub const KEY_ELAPSED_MS: &str = "elapsed_ms";
pub const KEY_REMAINING_MS: &str = "remaining_ms";
/// The executing block's remaining time (issue 699): the mirror
/// notification's interval clock, beside the workout clock `remaining_ms`.
pub const KEY_BLOCK_REMAINING_MS: &str = "block_remaining_ms";
pub const KEY_INTERVAL_INDEX: &str = "interval_index";
pub const KEY_REPEAT_INDEX: &str = "repeat_index";
/// The host-resolved effective target in watts (issue 695).
pub const KEY_TARGET_W: &str = "target_w";
/// The host-resolved control mode word (`erg` | `sim`, issue 695).
pub const KEY_CONTROL_MODE: &str = "control_mode";
/// The host-resolved scale in per cent of FTP (issue 695).
pub const KEY_SCALE_PERCENT: &str = "scale_percent";
/// The base FTP in watts (issue 695).
pub const KEY_FTP_W: &str = "ftp_w";
/// The effective FTP in watts (issue 695).
pub const KEY_EFFECTIVE_FTP_W: &str = "effective_ftp_w";
/// The SIM gear 0..9, absent in ERG (issue 695).
pub const KEY_GEAR_LEVEL: &str = "gear_level";
/// `true` on a free ride, `false`/absent on a planned ride (issue 695).
pub const KEY_FREE_RIDE: &str = "free_ride";
/// The device id of the member whose shell runs the ride (the ride host,
/// issue 695).
pub const KEY_HOST: &str = "host";
/// The ride's start instant (epoch milliseconds); absent/0 when unknown.
pub const KEY_STARTED_AT_MS: &str = "started_at_ms";
pub const KEY_SEQ: &str = "seq";
pub const KEY_TICK: &str = "tick";
pub const KEY_NOW_MS: &str = "now_ms";
pub const KEY_LAST_ACTION: &str = "last_action";
pub const KEY_APPLIED_EVENTS: &str = "applied_events";
/// CLU-10: the one finalisation of the session's ride — the ride id the Main
/// finalised, the digest of the Main's shadow log it finalised from, the log's
/// row count and the instant. Written once per ride by the Main.
pub const KEY_FINALISED_RIDE: &str = "finalised_ride";
pub const KEY_FINALISED_DIGEST: &str = "finalised_digest";
pub const KEY_FINALISED_ROWS: &str = "finalised_rows";
pub const KEY_FINALISED_AT: &str = "finalised_at";

/// The phase word of a running session.
pub const PHASE_RUNNING: &str = sb_domain::cluster_session::RIDE_PHASE_RUNNING;
/// The phase word of a paused session.
pub const PHASE_PAUSED: &str = sb_domain::cluster_session::RIDE_PHASE_PAUSED;
/// The phase word of a finished session.
pub const PHASE_FINISHED: &str = sb_domain::cluster_session::RIDE_PHASE_FINISHED;
/// The phase word of a discarded session (SYNC-18: ended with no trace).
pub const PHASE_DISCARDED: &str = sb_domain::cluster_session::RIDE_PHASE_DISCARDED;

/// Why a document operation failed: a blob that is truncated or corrupted,
/// or an export that could not be encoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateError {
    Corrupt(String),
    Encode(String),
}

impl fmt::Display for StateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StateError::Corrupt(reason) => write!(f, "corrupt session document: {reason}"),
            StateError::Encode(reason) => write!(f, "session document encode: {reason}"),
        }
    }
}

impl std::error::Error for StateError {}

/// One last-writer-wins record of the document's `writes` list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct WriteRecord {
    section: String,
    key: String,
    value: String,
    updated_at_ms: i64,
    seq: u64,
    source: String,
    /// The ride this write belongs to; `""` before a ride started.
    #[serde(default)]
    ride_id: String,
}

/// One event as the document stores it (the `events` map value).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct EventRecord {
    id: String,
    action: String,
    requested_at_ms: i64,
    applied: bool,
    /// The ride this event belongs to; `""` before a ride started.
    #[serde(default)]
    ride_id: String,
}

/// One owner-published inventory row with its measured quality (CLU-15): the
/// owner is the only writer of its own row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedRow {
    pub device_id: String,
    pub peripheral_id: String,
    pub name: String,
    pub kind: String,
    pub protocol: String,
    pub capability: String,
    pub score: u8,
    pub rssi_dbm: Option<i16>,
    pub rtt_p95_ms: Option<u32>,
    pub loss_permille: Option<u32>,
    /// When the owner published this row (epoch milliseconds).
    pub at_ms: i64,
}

/// The 1 Hz metric series of one `(device, peripheral, metric)` source, kept
/// to the last 120 s (`SNAPSHOT_METRICS_MS`): `samples` is `(at_ms, value)`
/// ascending by the owner's receipt timestamp.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetricSeries {
    pub device_id: String,
    pub peripheral_id: String,
    pub metric: String,
    /// The ride this series belongs to; `""` before a ride started.
    #[serde(default)]
    pub ride_id: String,
    /// The owner's receipt timestamp of the newest sample (epoch milliseconds).
    pub at_ms: i64,
    pub samples: Vec<(i64, i64)>,
}

impl MetricSeries {
    /// The series key in the document: `device/peripheral/metric`.
    pub fn key(&self) -> String {
        format!("{}/{}/{}", self.device_id, self.peripheral_id, self.metric)
    }

    /// Drop the samples older than the 120 s window of `at_ms`; answers how
    /// many samples were dropped.
    pub fn prune(&mut self, at_ms: i64) -> usize {
        let before = self.samples.len();
        let cutoff = at_ms - SNAPSHOT_METRICS_MS;
        self.samples.retain(|(sample_at, _)| *sample_at >= cutoff);
        before - self.samples.len()
    }
}

/// The drop rule of Q19/Q20 (CLU-08) applied when a view is built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropRule {
    /// This member is the Main.
    pub is_main: bool,
    /// Epoch milliseconds on the lane's clock.
    pub now_ms: i64,
    /// A non-Main: the epoch milliseconds at which the last document update
    /// arrived from the Main (`None` = never heard from it).
    pub main_relay_ms: Option<i64>,
}

impl DropRule {
    /// `true` while a non-Main no longer receives document updates from the
    /// Main: the overview states `reconnecting cluster`.
    pub fn reconnecting(&self) -> bool {
        !self.is_main
            && self
                .main_relay_ms
                .is_none_or(|at| self.now_ms - at >= DROP_AFTER_MS)
    }

    /// Whether a value published by `source` at `at_ms` stays in the view: the
    /// own values always; on a non-Main every foreign value only while the
    /// Main's updates arrive; on the Main a foreign value only while its owner
    /// keeps refreshing it.
    pub fn keeps(&self, source: &str, own: &str, at_ms: i64) -> bool {
        if source == own {
            return true;
        }
        if self.is_main {
            self.now_ms - at_ms < DROP_AFTER_MS
        } else {
            !self.reconnecting()
        }
    }
}

/// The read view of the replicated session document after the drop rule
/// (CLU-08, CLU-09): what the lane publishes and the tests read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionDocView {
    /// The session document is live on this member: it is the Main, or it has
    /// applied the Main's snapshot. `false` = the member still shows `joining`.
    pub joined: bool,
    /// The session-state words of the Main (`phase`, `ride_id`, `elapsed_ms`,
    /// `seq`, `tick`, `now_ms`, …).
    pub session: BTreeMap<String, String>,
    /// The id of the adjusted plan object being executed.
    pub plan_id: Option<String>,
    /// The adjusted plan object being executed (not the template).
    pub plan: Option<String>,
    /// The settings winners.
    pub settings: BTreeMap<String, String>,
    /// The athlete-value winners.
    pub athlete: BTreeMap<String, String>,
    /// The plain desired values (watts, mode, scale, gear) after PLT-17.
    pub desired: BTreeMap<String, String>,
    /// The event list in the Main's order: `(requested_at, id)`.
    pub events: Vec<SessionEvent>,
    /// The owner-published inventory rows the drop rule keeps, keyed by
    /// peripheral id.
    pub inventory: BTreeMap<String, PublishedRow>,
    /// The kept metric series, keyed by `device/peripheral/metric`.
    pub metrics: BTreeMap<String, MetricSeries>,
    /// `reconnecting cluster`: a non-Main no longer receives from the Main.
    pub reconnecting: bool,
}

impl SessionDocView {
    /// The Main's session sequence (`seq`).
    pub fn seq(&self) -> u64 {
        self.session
            .get(KEY_SEQ)
            .and_then(|value| value.parse().ok())
            .unwrap_or(0)
    }

    /// The 1 Hz tick count of the session.
    pub fn tick(&self) -> u64 {
        self.session
            .get(KEY_TICK)
            .and_then(|value| value.parse().ok())
            .unwrap_or(0)
    }

    /// The Main's clock at its last write (epoch milliseconds), `None` before
    /// the first tick.
    pub fn now_ms(&self) -> Option<i64> {
        self.session
            .get(KEY_NOW_MS)
            .and_then(|value| value.parse().ok())
    }

    /// The session phase word (`running` | `paused` | `finished`).
    pub fn phase(&self) -> Option<&str> {
        self.session.get(KEY_PHASE).map(String::as_str)
    }

    /// One desired value (watts, mode, scale, gear) after PLT-17.
    pub fn desired_value(&self, key: &str) -> Option<&str> {
        self.desired.get(key).map(String::as_str)
    }

    /// The events the Main has not applied yet, in its order.
    pub fn pending_events(&self) -> Vec<&SessionEvent> {
        self.events.iter().filter(|event| !event.applied).collect()
    }

    /// The ids of the applied events (a re-sync never applies one twice).
    pub fn applied_event_ids(&self) -> Vec<&str> {
        self.events
            .iter()
            .filter(|event| event.applied)
            .map(|event| event.id.as_str())
            .collect()
    }
}

/// The replicated session document of one member (CLU-08, CLU-09).
#[derive(Debug, Clone)]
pub struct SessionDocument {
    doc: LoroDoc,
}

impl SessionDocument {
    /// A fresh document with this member's `peer_id` (one per device, so
    /// concurrent writes never collide).
    pub fn new(peer_id: u64) -> Self {
        let doc = LoroDoc::new();
        let _ = doc.set_peer_id(peer_id);
        Self { doc }
    }

    /// This member's Loro peer id.
    pub fn peer_id(&self) -> u64 {
        self.doc.peer_id()
    }

    /// Build a document from a snapshot of the Main: the snapshot is applied
    /// **atomically** onto a fresh document, so a truncated or corrupted blob
    /// answers [`StateError::Corrupt`] and leaves nothing half applied (loro
    /// verifies the blob's checksum before it applies any of it).
    pub fn from_snapshot(peer_id: u64, bytes: &[u8]) -> Result<Self, StateError> {
        let document = Self::new(peer_id);
        document.import(bytes)?;
        Ok(document)
    }

    /// The full snapshot of the document (`ExportMode::Snapshot`): everything
    /// a late joiner needs in one atomic blob (CLU-09).
    pub fn export_snapshot(&self) -> Result<Vec<u8>, StateError> {
        self.doc
            .export(ExportMode::Snapshot)
            .map_err(|error| StateError::Encode(error.to_string()))
    }

    /// The encoded state vector: what the joiner tells the Main it already has.
    pub fn state_vector(&self) -> Vec<u8> {
        self.doc.state_vv().encode()
    }

    /// The state vector of this document.
    pub fn version(&self) -> VersionVector {
        self.doc.state_vv()
    }

    /// The incremental updates since `from` (the increments after a snapshot
    /// or the next gossip step); `None` while `from` already covers the
    /// document.
    pub fn export_updates_since(
        &self,
        from: &VersionVector,
    ) -> Result<Option<Vec<u8>>, StateError> {
        if &self.doc.state_vv() == from {
            return Ok(None);
        }
        let bytes = self
            .doc
            .export(ExportMode::Updates {
                from: std::borrow::Cow::Borrowed(from),
            })
            .map_err(|error| StateError::Encode(error.to_string()))?;
        if bytes.is_empty() {
            Ok(None)
        } else {
            Ok(Some(bytes))
        }
    }

    /// Import one update or snapshot blob; a corrupted blob is an error and
    /// changes nothing.
    pub fn import(&self, bytes: &[u8]) -> Result<(), StateError> {
        self.doc
            .import(bytes)
            .map(|_| ())
            .map_err(|error| StateError::Corrupt(error.to_string()))
    }

    fn commit(&self) {
        self.doc.commit();
    }

    fn map(&self, name: &str) -> LoroMap {
        self.doc.get_map(name)
    }

    // --- the session state words (written by the Main) -------------------

    /// Write one session-state word.
    pub fn put_session(&self, key: &str, value: &str) {
        let _ = self.map("session").insert(key, value.to_string());
        self.commit();
    }

    /// Write the ride position words of one host tick in one document commit
    /// (issue 695): every joined member may publish them (no Main gate).
    pub fn write_position(&self, position: &sb_ports::ClusterRidePosition) {
        let map = self.map("session");
        let put = |key: &str, value: &str| {
            let _ = map.insert(key, value.to_string());
        };
        put(KEY_PHASE, &position.phase);
        put(KEY_HOST, &position.host_device_id);
        if position.started_at_ms > 0 {
            put(KEY_STARTED_AT_MS, &position.started_at_ms.to_string());
        } else if map.get(KEY_STARTED_AT_MS).is_some() {
            let _ = map.delete(KEY_STARTED_AT_MS);
        }
        put(KEY_ELAPSED_MS, &position.elapsed_ms.to_string());
        put(KEY_REMAINING_MS, &position.remaining_ms.to_string());
        put(
            KEY_BLOCK_REMAINING_MS,
            &position.block_remaining_ms.to_string(),
        );
        if let Some(index) = position.interval_index {
            put(KEY_INTERVAL_INDEX, &index.to_string());
        }
        if let Some(index) = position.repeat_index {
            put(KEY_REPEAT_INDEX, &index.to_string());
        }
        if let Some(watts) = position.target_w {
            put(KEY_TARGET_W, &watts.to_string());
        } else if map.get(KEY_TARGET_W).is_some() {
            let _ = map.delete(KEY_TARGET_W);
        }
        put(KEY_CONTROL_MODE, &position.control_mode);
        put(KEY_SCALE_PERCENT, &position.scale_percent.to_string());
        put(KEY_FTP_W, &position.ftp_w.to_string());
        put(KEY_EFFECTIVE_FTP_W, &position.effective_ftp_w.to_string());
        if let Some(gear) = position.gear_level {
            put(KEY_GEAR_LEVEL, &gear.to_string());
        } else if map.get(KEY_GEAR_LEVEL).is_some() {
            let _ = map.delete(KEY_GEAR_LEVEL);
        }
        put(
            KEY_FREE_RIDE,
            if position.free_ride { "true" } else { "false" },
        );
        self.commit();
    }

    /// One session-state word, `None` before it was written.
    pub fn session(&self, key: &str) -> Option<String> {
        self.map("session")
            .get(key)
            .and_then(|value| value_string(&value))
    }

    /// One session-state word as a number, `0` while absent or unparsable.
    pub fn session_u64(&self, key: &str) -> u64 {
        self.session(key)
            .and_then(|value| value.parse().ok())
            .unwrap_or(0)
    }

    /// Increment one numeric session-state word and answer its new value.
    pub fn bump_session(&self, key: &str) -> u64 {
        let next = self.session_u64(key) + 1;
        self.put_session(key, &next.to_string());
        next
    }

    /// The adjusted plan object being executed (CLU-09 "the adjusted plan
    /// object being executed, not the template file").
    pub fn set_plan(&self, plan_id: &str, plan: &str, at_ms: i64) {
        let map = self.map("plan");
        let _ = map.insert("plan_id", plan_id.to_string());
        let _ = map.insert("plan", plan.to_string());
        let _ = map.insert("at_ms", at_ms);
        self.commit();
    }

    /// The plan id and the plan object, `None` while no plan was written.
    pub fn plan(&self) -> (Option<String>, Option<String>) {
        let map = self.map("plan");
        let plan_id = map.get("plan_id").and_then(|value| value_string(&value));
        let plan = map.get("plan").and_then(|value| value_string(&value));
        (plan_id, plan)
    }

    // --- last-writer-wins values (PLT-17) --------------------------------

    /// Append one last-writer-wins record: `section` is `settings`, `athlete`
    /// or `desired`; the value is the plain value word or JSON.
    #[allow(clippy::too_many_arguments)]
    pub fn write_lww(
        &self,
        section: &str,
        key: &str,
        value: &str,
        updated_at_ms: i64,
        seq: u64,
        source: &str,
        ride_id: &str,
    ) {
        let record = WriteRecord {
            section: section.to_string(),
            key: key.to_string(),
            value: value.to_string(),
            updated_at_ms,
            seq,
            source: source.to_string(),
            ride_id: ride_id.to_string(),
        };
        if let Ok(json) = serde_json::to_string(&record)
            && self.doc.get_list("writes").push(json).is_ok()
        {
            self.commit();
        }
    }

    /// A plain desired value of the PLT-17 rule (watts, mode, scale, gear).
    pub fn write_desired(
        &self,
        key: &str,
        value: &str,
        updated_at_ms: i64,
        seq: u64,
        source: &str,
        ride_id: &str,
    ) {
        self.write_lww(
            SECTION_DESIRED,
            key,
            value,
            updated_at_ms,
            seq,
            source,
            ride_id,
        );
    }

    fn lww(&self, section: &str) -> BTreeMap<String, (String, String, String)> {
        let list = self.doc.get_list("writes");
        let mut winners: BTreeMap<String, WriteRecord> = BTreeMap::new();
        for index in 0..list.len() {
            let Some(text) = list.get(index).and_then(|value| value_string(&value)) else {
                continue;
            };
            let Ok(record) = serde_json::from_str::<WriteRecord>(&text) else {
                continue;
            };
            if record.section != section {
                continue;
            }
            let wins = match winners.get(&record.key) {
                None => true,
                Some(current) => {
                    (record.updated_at_ms, record.seq, record.source.as_str())
                        > (current.updated_at_ms, current.seq, current.source.as_str())
                }
            };
            if wins {
                winners.insert(record.key.clone(), record);
            }
        }
        winners
            .into_iter()
            .map(|(key, record)| (key, (record.value, record.source, record.ride_id)))
            .collect()
    }

    // --- the event list (CLU-08, CLU-10) ---------------------------------

    /// Submit a one-shot action as an event: a new unique id is a new request
    /// (two devices requesting the same action are two requests), the same id
    /// is the same request (a re-sync never queues it twice).
    pub fn submit_event(
        &self,
        id: &str,
        action: SessionAction,
        requested_at_ms: i64,
        ride_id: &str,
    ) -> SubmitOutcome {
        let events = self.map("events");
        if events.get(id).is_some() {
            return SubmitOutcome::AlreadyKnown;
        }
        let record = EventRecord {
            id: id.to_string(),
            action: action.word().to_string(),
            requested_at_ms,
            applied: false,
            ride_id: ride_id.to_string(),
        };
        let Ok(json) = serde_json::to_string(&record) else {
            return SubmitOutcome::AlreadyKnown;
        };
        if events.insert(id, json).is_ok() {
            self.commit();
            SubmitOutcome::Queued
        } else {
            SubmitOutcome::AlreadyKnown
        }
    }

    /// The parsed event records in the Main's order: `requested at`
    /// ascending, ties by the unique id.
    fn parsed_events(&self) -> Vec<(EventRecord, SessionAction)> {
        let events = self.map("events");
        let mut out: Vec<(EventRecord, SessionAction)> = Vec::new();
        for key in events.keys() {
            let id = key.to_string();
            let Some(text) = events
                .get(id.as_str())
                .and_then(|value| value_string(&value))
            else {
                continue;
            };
            let Ok(record) = serde_json::from_str::<EventRecord>(&text) else {
                continue;
            };
            let Some(action) = action_from_word(&record.action) else {
                continue;
            };
            out.push((record, action));
        }
        out.sort_by(|(a, _), (b, _)| {
            a.requested_at_ms
                .cmp(&b.requested_at_ms)
                .then_with(|| a.id.cmp(&b.id))
        });
        out
    }

    /// The event list ordered by the Main: `requested at` ascending, ties by
    /// the unique id.
    pub fn events(&self) -> Vec<SessionEvent> {
        self.parsed_events()
            .into_iter()
            .map(|(record, action)| SessionEvent {
                id: record.id,
                action,
                requested_at_ms: record.requested_at_ms,
                applied: record.applied,
            })
            .collect()
    }

    /// The event list of one ride only, in the Main's order.
    pub fn events_for(&self, ride_id: &str) -> Vec<SessionEvent> {
        self.parsed_events()
            .into_iter()
            .filter(|(record, _)| record.ride_id == ride_id)
            .map(|(record, action)| SessionEvent {
                id: record.id,
                action,
                requested_at_ms: record.requested_at_ms,
                applied: record.applied,
            })
            .collect()
    }

    /// Apply one event by its unique id, exactly once: a re-sync (an event
    /// that already carries the applied mark) answers `AlreadyApplied`.
    pub fn apply_event(&self, id: &str) -> ApplyOutcome {
        let events = self.map("events");
        let Some(text) = events.get(id).and_then(|value| value_string(&value)) else {
            return ApplyOutcome::Unknown;
        };
        let Ok(mut record) = serde_json::from_str::<EventRecord>(&text) else {
            return ApplyOutcome::Unknown;
        };
        let Some(action) = action_from_word(&record.action) else {
            return ApplyOutcome::Unknown;
        };
        if record.applied {
            return ApplyOutcome::AlreadyApplied;
        }
        record.applied = true;
        if let Ok(json) = serde_json::to_string(&record) {
            let _ = events.insert(id, json);
            self.commit();
        }
        ApplyOutcome::Applied(action)
    }

    /// The next pending event of `ride_id` in the Main's order, applied and
    /// marked applied; `None` while nothing of that ride is pending (an older
    /// ride's pending events stay pending, never applied).
    pub fn apply_next_event(&self, ride_id: &str) -> Option<(String, SessionAction)> {
        let next = self
            .parsed_events()
            .into_iter()
            .find(|(record, _)| !record.applied && record.ride_id == ride_id)?;
        match self.apply_event(&next.0.id) {
            ApplyOutcome::Applied(action) => Some((next.0.id, action)),
            _ => None,
        }
    }

    // --- owner-published keys --------------------------------------------

    /// Publish the inventory row (and its score) of one peripheral owned by
    /// this member (CLU-15).
    pub fn publish_inventory(&self, row: &PublishedRow) {
        let key = format!("inventory/{}/{}", row.device_id, row.peripheral_id);
        if let Ok(json) = serde_json::to_string(row)
            && self.map("published").insert(&key, json).is_ok()
        {
            self.commit();
        }
    }

    /// The owner-published inventory rows.
    pub fn published_inventory(&self) -> Vec<PublishedRow> {
        let map = self.map("published");
        let mut rows = Vec::new();
        for key in map.keys() {
            let key = key.to_string();
            if !key.starts_with("inventory/") {
                continue;
            }
            let Some(text) = map.get(key.as_str()).and_then(|value| value_string(&value)) else {
                continue;
            };
            if let Ok(row) = serde_json::from_str::<PublishedRow>(&text) {
                rows.push(row);
            }
        }
        rows
    }

    /// Append one 1 Hz sample to the owner-published series of
    /// `(device, peripheral, metric)` for `ride_id` and keep the series to the
    /// last 120 s. A stored series of another ride starts fresh.
    pub fn publish_metric(
        &self,
        ride_id: &str,
        device_id: &str,
        peripheral_id: &str,
        metric: &str,
        value: i64,
        at_ms: i64,
    ) {
        let key = format!("{device_id}/{peripheral_id}/{metric}");
        let map = self.map("metrics");
        let mut series = map
            .get(key.as_str())
            .and_then(|value| value_string(&value))
            .and_then(|text| serde_json::from_str::<MetricSeries>(&text).ok())
            .filter(|series| series.ride_id == ride_id)
            .unwrap_or_else(|| MetricSeries {
                device_id: device_id.to_string(),
                peripheral_id: peripheral_id.to_string(),
                metric: metric.to_string(),
                ride_id: ride_id.to_string(),
                at_ms,
                samples: Vec::new(),
            });
        match series.samples.last_mut() {
            // One sample per instant: the same second replaces, never doubles.
            Some(last) if last.0 == at_ms => last.1 = value,
            _ => series.samples.push((at_ms, value)),
        }
        series.at_ms = at_ms;
        series.prune(at_ms);
        if let Ok(json) = serde_json::to_string(&series)
            && map.insert(key.as_str(), json).is_ok()
        {
            self.commit();
        }
    }

    /// The owner-published metric series.
    pub fn metric_series(&self) -> Vec<MetricSeries> {
        let map = self.map("metrics");
        let mut series = Vec::new();
        for key in map.keys() {
            let key = key.to_string();
            let Some(text) = map.get(key.as_str()).and_then(|value| value_string(&value)) else {
                continue;
            };
            if let Ok(series_one) = serde_json::from_str::<MetricSeries>(&text) {
                series.push(series_one);
            }
        }
        series
    }

    /// Trim every metric series to the 120 s window of `now_ms`; answers how
    /// many samples were dropped. The Main runs this at its 1 Hz tick.
    pub fn prune_metrics(&self, now_ms: i64) -> usize {
        let map = self.map("metrics");
        let mut dropped = 0;
        for key in map.keys() {
            let key = key.to_string();
            let Some(text) = map.get(key.as_str()).and_then(|value| value_string(&value)) else {
                continue;
            };
            let Ok(mut series) = serde_json::from_str::<MetricSeries>(&text) else {
                continue;
            };
            let pruned = series.prune(now_ms);
            if pruned > 0
                && let Ok(json) = serde_json::to_string(&series)
            {
                let _ = map.insert(key.as_str(), json);
                dropped += pruned;
            }
        }
        if dropped > 0 {
            self.commit();
        }
        dropped
    }

    // --- the view ---------------------------------------------------------

    /// The read view after the drop rule of `rule` (CLU-08, CLU-09): a
    /// non-Main that no longer receives the Main's updates drops the shared
    /// state that came from the Main (the session words, the plan) and every
    /// value of another member; the own values stay.
    pub fn view(&self, own_device: &str, rule: &DropRule) -> SessionDocView {
        let reconnecting = rule.reconnecting();
        let keep_foreign = !reconnecting;
        let session = if keep_foreign {
            map_strings(&self.map("session"))
        } else {
            BTreeMap::new()
        };
        let (plan_id, plan) = self.plan();
        let (plan_id, plan) = if keep_foreign {
            (plan_id, plan)
        } else {
            (None, None)
        };
        // The current ride of the document (unfiltered by the drop rule):
        // only the ride-owned sections carry a ride scope; the session map is
        // still filtered as a whole above.
        let current_ride = self.session(KEY_RIDE_ID).unwrap_or_default();
        let section = |name: &str| -> BTreeMap<String, String> {
            self.lww(name)
                .into_iter()
                .filter(|(_, (_, source, _))| keep_foreign || source == own_device)
                .map(|(key, (value, _, _))| (key, value))
                .collect()
        };
        let desired: BTreeMap<String, String> = self
            .lww(SECTION_DESIRED)
            .into_iter()
            .filter(|(_, (_, source, ride_id))| {
                (keep_foreign || source == own_device) && *ride_id == current_ride
            })
            .map(|(key, (value, _, _))| (key, value))
            .collect();
        let inventory: BTreeMap<String, PublishedRow> = self
            .published_inventory()
            .into_iter()
            .filter(|row| rule.keeps(&row.device_id, own_device, row.at_ms))
            .map(|row| (row.peripheral_id.clone(), row))
            .collect();
        let metrics: BTreeMap<String, MetricSeries> = self
            .metric_series()
            .into_iter()
            .filter(|series| {
                series.ride_id == current_ride
                    && rule.keeps(&series.device_id, own_device, series.at_ms)
            })
            .map(|series| (series.key(), series))
            .collect();
        SessionDocView {
            joined: true,
            session,
            plan_id,
            plan,
            settings: section(SECTION_SETTINGS),
            athlete: section(SECTION_ATHLETE),
            desired,
            events: self.events_for(&current_ride),
            inventory,
            metrics,
            reconnecting,
        }
    }

    /// The joins the document holds (the session words that are set): used to
    /// tell "an empty formation document" from "a session in progress".
    pub fn is_empty(&self) -> bool {
        self.doc.len_ops() == 0
    }
}

/// The wire answer to a sync request: the joiner side of the handshake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotApply {
    /// The snapshot applied atomically: the joiner is live and consumes the
    /// increments from `seq` on.
    Applied { seq: u64 },
    /// The snapshot was truncated or corrupted: nothing was applied, the
    /// bytes are discarded and the joiner asks again.
    Discarded(String),
}

/// Apply one snapshot blob of the Main onto the joiner's document: on success
/// the fresh document replaces `document` in one step and the joiner is
/// `joined`; on a truncated or corrupted blob nothing changes, the discard
/// counter rises and the next request goes out (CLU-09).
pub fn apply_snapshot(
    document: &mut Option<SessionDocument>,
    joined: &mut bool,
    discards: &mut u32,
    peer_id: u64,
    seq: u64,
    bytes: &[u8],
) -> SnapshotApply {
    if *joined {
        return SnapshotApply::Applied { seq };
    }
    match SessionDocument::from_snapshot(peer_id, bytes) {
        Ok(fresh) => {
            *document = Some(fresh);
            *joined = true;
            SnapshotApply::Applied { seq }
        }
        Err(error) => {
            *discards = discards.saturating_add(1);
            SnapshotApply::Discarded(error.to_string())
        }
    }
}

fn action_from_word(word: &str) -> Option<SessionAction> {
    use sb_domain::cluster_session::SessionAction::{
        EndRide, Next, Pause, Resume, SkipInterval, Stop,
    };
    [SkipInterval, Next, Stop, EndRide, Pause, Resume]
        .into_iter()
        .find(|action| action.word() == word)
}

fn value_string(value: &ValueOrContainer) -> Option<String> {
    loro_value_string(&value.get_deep_value())
}

fn loro_value_string(value: &LoroValue) -> Option<String> {
    match value {
        LoroValue::String(text) => Some(text.to_string()),
        LoroValue::I64(number) => Some(number.to_string()),
        LoroValue::Double(number) => Some(number.to_string()),
        LoroValue::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}

fn map_strings(map: &LoroMap) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let LoroValue::Map(entries) = map.get_deep_value() {
        for (key, value) in entries.iter() {
            if let Some(text) = loro_value_string(value) {
                out.insert(key.clone(), text);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_domain::cluster_session::{ApplyOutcome, SubmitOutcome};

    const A: &str = "0000000000000000000000000000000a";
    const B: &str = "0000000000000000000000000000000b";

    fn sync(a: &SessionDocument, b: &SessionDocument) {
        let updates = a.export_updates_since(&b.version()).expect("a exports");
        if let Some(bytes) = updates {
            b.import(&bytes).expect("b imports");
        }
        let updates = b.export_updates_since(&a.version()).expect("b exports");
        if let Some(bytes) = updates {
            a.import(&bytes).expect("a imports");
        }
    }

    #[test]
    fn desired_values_converge_and_the_later_write_wins() {
        let a = SessionDocument::new(1);
        let b = SessionDocument::new(2);
        a.write_desired("watts", "210", 1_000, 0, A, "");
        b.write_desired("watts", "240", 2_000, 0, B, "");
        a.write_desired("mode", "erg", 1_500, 1, A, "");
        b.write_desired("gear", "5", 1_200, 0, B, "");
        sync(&a, &b);
        let rule = DropRule {
            is_main: true,
            now_ms: 3_000,
            main_relay_ms: None,
        };
        let view_a = a.view(A, &rule);
        let view_b = b.view(B, &rule);
        assert_eq!(view_a.desired, view_b.desired, "both members converge");
        assert_eq!(view_a.desired_value("watts"), Some("240"));
        assert_eq!(view_a.desired_value("mode"), Some("erg"));
        assert_eq!(view_a.desired_value("gear"), Some("5"));

        // An exact tie on `updated_at` is ordered by the Main's sequence, then
        // the source device id (PLT-17) — whichever order the writes arrive.
        let c = SessionDocument::new(3);
        c.write_desired("scale", "95", 5_000, 7, B, "");
        a.write_desired("scale", "102", 5_000, 8, A, "");
        sync(&a, &c);
        sync(&a, &b);
        assert_eq!(a.view(A, &rule).desired_value("scale"), Some("102"));
        assert_eq!(b.view(B, &rule).desired_value("scale"), Some("102"));
        assert_eq!(c.view("c3", &rule).desired_value("scale"), Some("102"));
    }

    #[test]
    fn an_event_is_applied_exactly_once_and_a_resync_never_applies_it_twice() {
        let main = SessionDocument::new(1);
        let other = SessionDocument::new(2);
        assert_eq!(
            main.submit_event("e-1", SessionAction::Pause, 1_000, ""),
            SubmitOutcome::Queued
        );
        assert_eq!(
            main.submit_event("e-1", SessionAction::Pause, 1_000, ""),
            SubmitOutcome::AlreadyKnown,
            "the same unique id is the same request"
        );
        assert_eq!(
            main.apply_event("e-1"),
            ApplyOutcome::Applied(SessionAction::Pause)
        );
        assert_eq!(
            main.apply_event("e-1"),
            ApplyOutcome::AlreadyApplied,
            "a stored applied event is never applied again"
        );
        assert!(main.apply_next_event("").is_none());

        // A re-sync: the joiner takes the snapshot and must not apply it again.
        let snapshot = main.export_snapshot().expect("snapshot");
        let joiner = SessionDocument::from_snapshot(9, &snapshot).expect("joiner imports");
        let events = joiner.events();
        assert_eq!(events.len(), 1);
        assert!(events[0].applied);
        assert_eq!(
            joiner.apply_event("e-1"),
            ApplyOutcome::AlreadyApplied,
            "a re-sync never applies an event twice"
        );
        assert!(joiner.apply_next_event("").is_none());

        // Two devices requesting the same action are two requests.
        other.submit_event("e-2", SessionAction::SkipInterval, 2_000, "");
        other.submit_event("e-3", SessionAction::Stop, 2_000, "");
        sync(&main, &other);
        let pending: Vec<_> = main
            .events()
            .into_iter()
            .filter(|event| !event.applied)
            .collect();
        assert_eq!(pending.len(), 2, "two requests, two events");
        assert_eq!(
            main.apply_next_event("").map(|(id, _)| id),
            Some("e-2".into())
        );
        assert_eq!(
            main.apply_next_event("").map(|(id, _)| id),
            Some("e-3".into())
        );
        let rule = DropRule {
            is_main: true,
            now_ms: 3_000,
            main_relay_ms: None,
        };
        assert_eq!(
            main.view(A, &rule).applied_event_ids(),
            vec!["e-1", "e-2", "e-3"]
        );
        assert!(main.view(A, &rule).pending_events().is_empty());
    }

    #[test]
    fn the_event_order_is_requested_at_then_unique_id() {
        let doc = SessionDocument::new(1);
        doc.submit_event("e-b", SessionAction::Next, 2_000, "");
        doc.submit_event("e-a", SessionAction::Stop, 2_000, "");
        doc.submit_event("e-c", SessionAction::Resume, 1_000, "");
        let ids: Vec<String> = doc.events().into_iter().map(|event| event.id).collect();
        assert_eq!(
            ids,
            vec!["e-c".to_string(), "e-a".to_string(), "e-b".to_string()]
        );
    }

    #[test]
    fn a_truncated_or_corrupted_snapshot_is_discarded_and_never_applied() {
        let main = SessionDocument::new(1);
        main.put_session(KEY_PHASE, PHASE_RUNNING);
        main.put_session(KEY_SEQ, "7");
        main.set_plan("plan-1", "{\"intervals\":[1,2,3]}", 1_000);
        let snapshot = main.export_snapshot().expect("snapshot");

        assert!(
            SessionDocument::from_snapshot(2, &snapshot[..snapshot.len() / 2]).is_err(),
            "a truncated snapshot is refused"
        );
        assert!(SessionDocument::from_snapshot(2, b"not a loro document").is_err());

        // The joiner side: a truncated blob is discarded, the joiner is not
        // joined and nothing of the session is applied; the good snapshot then
        // applies in one step.
        let mut document: Option<SessionDocument> = None;
        let mut joined = false;
        let mut discards = 0;
        let truncated = apply_snapshot(
            &mut document,
            &mut joined,
            &mut discards,
            2,
            7,
            &snapshot[..snapshot.len() / 2],
        );
        assert!(matches!(truncated, SnapshotApply::Discarded(_)));
        assert!(!joined, "a discarded snapshot never makes the joiner live");
        assert!(document.is_none(), "nothing partial is kept");
        assert_eq!(discards, 1);

        let applied = apply_snapshot(&mut document, &mut joined, &mut discards, 2, 7, &snapshot);
        assert_eq!(applied, SnapshotApply::Applied { seq: 7 });
        assert!(joined);
        let doc = document.expect("the snapshot applied");
        assert_eq!(doc.session(KEY_PHASE).as_deref(), Some(PHASE_RUNNING));
        assert_eq!(doc.session_u64(KEY_SEQ), 7);
        assert_eq!(doc.plan().1.as_deref(), Some("{\"intervals\":[1,2,3]}"));
    }

    #[test]
    fn the_metric_series_ticks_at_1hz_and_keeps_only_the_last_120_seconds() {
        let doc = SessionDocument::new(1);
        let start = 1_000_000;
        for second in 0..=200 {
            let at = start + second * 1_000;
            doc.publish_metric("", A, "trainer-1", "power", 200 + second, at);
        }
        let series = doc
            .metric_series()
            .into_iter()
            .find(|series| series.metric == "power")
            .expect("the power series");
        assert_eq!(series.samples.len(), 121, "the last 120 s at 1 Hz");
        assert_eq!(
            series.samples.first().map(|(at, _)| *at),
            Some(start + 80 * 1_000)
        );
        assert_eq!(series.samples.last().map(|(_, value)| *value), Some(400));

        // One sample per instant: the same second replaces, never doubles.
        doc.publish_metric("", A, "trainer-1", "power", 999, start + 200 * 1_000);
        let series = doc
            .metric_series()
            .into_iter()
            .find(|series| series.metric == "power")
            .expect("the power series");
        assert_eq!(series.samples.len(), 121);
        assert_eq!(series.samples.last().map(|(_, value)| *value), Some(999));

        // The Main's 1 Hz prune drops what aged out of the window.
        let dropped = doc.prune_metrics(start + 300 * 1_000);
        assert!(dropped > 0, "the old samples leave the window");
        let series = doc
            .metric_series()
            .into_iter()
            .find(|series| series.metric == "power")
            .expect("the power series");
        assert!(
            series
                .samples
                .iter()
                .all(|(at, _)| *at >= start + 180 * 1_000)
        );
    }

    #[test]
    fn the_drop_rule_clears_values_that_stop_arriving() {
        let main = SessionDocument::new(1);
        let other = SessionDocument::new(2);
        main.publish_inventory(&PublishedRow {
            device_id: A.to_string(),
            peripheral_id: "trainer-1".to_string(),
            name: "Trainer".to_string(),
            kind: "trainer".to_string(),
            protocol: "ble".to_string(),
            capability: "control".to_string(),
            score: 3,
            rssi_dbm: Some(-52),
            rtt_p95_ms: Some(18),
            loss_permille: Some(2),
            at_ms: 10_000,
        });
        main.publish_metric("", A, "trainer-1", "power", 210, 10_000);
        other.publish_inventory(&PublishedRow {
            device_id: B.to_string(),
            peripheral_id: "hr-1".to_string(),
            name: "HR strap".to_string(),
            kind: "heart_rate".to_string(),
            protocol: "ble".to_string(),
            capability: "read".to_string(),
            score: 3,
            rssi_dbm: Some(-60),
            rtt_p95_ms: Some(22),
            loss_permille: Some(1),
            at_ms: 10_000,
        });
        main.write_desired("watts", "210", 10_000, 3, A, "");
        other.write_desired("mode", "erg", 10_000, 3, B, "");
        main.put_session(KEY_PHASE, PHASE_RUNNING);
        sync(&main, &other);

        // On the Main: everything is kept while the secondary keeps refreshing.
        let main_fresh = DropRule {
            is_main: true,
            now_ms: 11_000,
            main_relay_ms: None,
        };
        assert!(main.view(A, &main_fresh).inventory.contains_key("hr-1"));
        assert!(!main_fresh.reconnecting());

        // On the Main: the secondary stopped refreshing — its value is dropped.
        let main_stale = DropRule {
            is_main: true,
            now_ms: 10_000 + DROP_AFTER_MS + 1,
            main_relay_ms: None,
        };
        let view = main.view(A, &main_stale);
        assert!(
            !view.inventory.contains_key("hr-1"),
            "the Main drops a stale secondary value"
        );
        assert!(
            view.inventory.contains_key("trainer-1"),
            "the own value stays"
        );
        assert!(
            view.metrics
                .contains_key("0000000000000000000000000000000a/trainer-1/power")
        );

        // On the non-Main: while the Main's updates arrive, everything stays.
        let other_live = DropRule {
            is_main: false,
            now_ms: 11_000,
            main_relay_ms: Some(10_500),
        };
        let view = other.view(B, &other_live);
        assert!(!view.reconnecting);
        assert!(view.inventory.contains_key("trainer-1"));
        assert!(
            view.metrics
                .contains_key("0000000000000000000000000000000a/trainer-1/power")
        );
        assert_eq!(view.desired_value("watts"), Some("210"));
        assert_eq!(view.phase(), Some(PHASE_RUNNING));

        // On the non-Main: the Main's updates stopped — every foreign value is
        // dropped and the overview states `reconnecting cluster`.
        let other_stale = DropRule {
            is_main: false,
            now_ms: 10_500 + DROP_AFTER_MS,
            main_relay_ms: Some(10_500),
        };
        let view = other.view(B, &other_stale);
        assert!(view.reconnecting, "reconnecting cluster");
        assert!(
            !view.inventory.contains_key("trainer-1"),
            "the Main's value is dropped"
        );
        assert!(view.inventory.contains_key("hr-1"), "the own value stays");
        assert!(view.metrics.is_empty(), "the Main's metrics are dropped");
        assert_eq!(
            view.desired_value("watts"),
            None,
            "a foreign desired value is dropped"
        );
        assert_eq!(
            view.desired_value("mode"),
            Some("erg"),
            "the own desired value stays"
        );
        assert!(
            view.session.is_empty(),
            "the Main's session words are dropped"
        );
        assert!(view.plan.is_none());

        // Never heard from the Main: reconnecting too.
        assert!(
            DropRule {
                is_main: false,
                now_ms: 11_000,
                main_relay_ms: None,
            }
            .reconnecting()
        );
    }

    #[test]
    fn the_view_carries_plan_settings_and_session_words() {
        let doc = SessionDocument::new(1);
        doc.put_session(KEY_RIDE_ID, "ride-1");
        doc.put_session(KEY_PHASE, PHASE_RUNNING);
        doc.put_session(KEY_ELAPSED_MS, "4200");
        doc.set_plan("plan-1", "{\"intervals\":[]}", 1_000);
        doc.write_lww(
            SECTION_SETTINGS,
            "retention_policy",
            "keepForever",
            1_000,
            0,
            A,
            "",
        );
        doc.write_lww(SECTION_ATHLETE, "ftp", "280", 1_000, 0, A, "");
        let rule = DropRule {
            is_main: true,
            now_ms: 2_000,
            main_relay_ms: None,
        };
        let view = doc.view(A, &rule);
        assert_eq!(
            view.session.get(KEY_RIDE_ID).map(String::as_str),
            Some("ride-1")
        );
        assert_eq!(view.phase(), Some(PHASE_RUNNING));
        assert_eq!(view.plan_id.as_deref(), Some("plan-1"));
        assert_eq!(view.plan.as_deref(), Some("{\"intervals\":[]}"));
        assert_eq!(
            view.settings.get("retention_policy").map(String::as_str),
            Some("keepForever")
        );
        assert_eq!(view.athlete.get("ftp").map(String::as_str), Some("280"));
        assert!(!doc.is_empty());
        assert!(SessionDocument::new(2).is_empty());
    }

    #[test]
    fn issue735_events_desired_and_metrics_are_scoped_to_the_documents_ride() {
        let doc = SessionDocument::new(1);
        doc.put_session(KEY_RIDE_ID, "ride-a");
        doc.write_desired("watts", "210", 1_000, 0, A, "ride-a");
        doc.submit_event("e-a", SessionAction::EndRide, 1_000, "ride-a");
        doc.publish_metric("ride-a", A, "trainer-1", "power", 210, 1_000);
        let rule = DropRule {
            is_main: true,
            now_ms: 1_100,
            main_relay_ms: None,
        };
        let view_a = doc.view(A, &rule);
        assert_eq!(view_a.desired_value("watts"), Some("210"));
        assert_eq!(view_a.events.len(), 1);
        assert_eq!(
            view_a
                .metrics
                .values()
                .next()
                .and_then(|series| series.samples.last())
                .map(|(_, value)| *value),
            Some(210)
        );

        // Ride B: nothing of ride A is visible; ride A's pending event is not
        // applied for ride B, and a metric of ride B starts a fresh series.
        doc.put_session(KEY_RIDE_ID, "ride-b");
        let view_b = doc.view(A, &rule);
        assert!(view_b.desired.is_empty());
        assert!(view_b.events.is_empty());
        assert!(view_b.metrics.is_empty());
        assert!(
            doc.apply_next_event("ride-b").is_none(),
            "ride A's pending event is never applied to ride B"
        );
        assert_eq!(
            doc.apply_next_event("ride-a").map(|(id, _)| id),
            Some("e-a".to_string())
        );
        doc.publish_metric("ride-b", A, "trainer-1", "power", 250, 2_000);
        doc.write_desired("gear", "5", 2_000, 0, A, "ride-b");
        doc.submit_event("e-b", SessionAction::Pause, 2_000, "ride-b");
        let view_b = doc.view(A, &rule);
        let series = view_b
            .metrics
            .get("0000000000000000000000000000000a/trainer-1/power")
            .expect("ride B's power series");
        assert_eq!(series.ride_id, "ride-b");
        assert_eq!(series.samples, vec![(2_000, 250)]);
        assert_eq!(view_b.desired_value("gear"), Some("5"));
        assert_eq!(
            view_b.desired_value("watts"),
            None,
            "ride A's desired write is not visible on ride B"
        );
        assert_eq!(
            doc.apply_next_event("ride-b").map(|(id, _)| id),
            Some("e-b".to_string())
        );
        // Ride A's parts are still there under its own ride id.
        doc.put_session(KEY_RIDE_ID, "ride-a");
        let view_a = doc.view(A, &rule);
        assert_eq!(view_a.desired_value("watts"), Some("210"));
        assert_eq!(view_a.desired_value("gear"), None);
        assert_eq!(view_a.events.len(), 1);
        // The LWW winner is picked across the whole session and then filtered
        // by the winning record's ride id: a newer write of the same key for
        // ride B hides ride A's older value instead of resurfacing it.
        doc.write_desired("watts", "240", 2_000, 0, A, "ride-b");
        assert_eq!(doc.view(A, &rule).desired_value("watts"), None);
        doc.put_session(KEY_RIDE_ID, "ride-b");
        assert_eq!(doc.view(A, &rule).desired_value("watts"), Some("240"));
    }
}
