//! The replication use case (Cluster-Sync replication slice, CLU-20, CLU-21,
//! CLU-22, PLT-05, PLT-06, PLT-13; `docs/planning/cluster-sync-plan.md` §4.1,
//! §4.6).
//!
//! The use case owns no technology: the replication state arrives as a
//! `sb_ports::PeerReplicationState` inside the cluster snapshot, and this
//! module turns it into the DTO-near view:
//!
//! * the four state words stay the contract words (`current`, `pending`,
//!   `stale`, `blocked` — PLT-05: `pending` is a state, never an error);
//! * the HLC of the last change becomes `physMs` / `logical` / `deviceShortId`
//!   (the last four hex of the device id — the `tie-break 8f3c` of DSN-10);
//! * the replaced-value row becomes the machine `key` word (`ftp`,
//!   `maxHrBpm`, …) plus the name of the peer that sent the new value, which
//!   is what the later UI message names; the sentence with the unit (`W`,
//!   `%`, `bpm`) belongs to `ui/src/copy/strings.ts` (PLT-19).

use sb_ports::{EntityKind, PeerReplicationState, ReplacedValue, short_id};

pub use sb_ports::ReplicationState;

/// The HLC of the last replicated change as the view carries it: the local
/// instant, the logical counter and the short device id (`tie-break 8f3c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterHlcView {
    pub phys_ms: u64,
    pub logical: u32,
    pub device_short_id: String,
}

/// One replaced local value: the old and the new value as text, the device
/// that sent the new value and its name, and the instant it arrived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterReplacedValueView {
    /// The machine word of the value (`ftp`, `ftpIsDefault`, `maxHrBpm`, …).
    pub key: String,
    pub old_value: String,
    pub new_value: String,
    pub from_device_id: String,
    /// The paired peer's display name; the device id when the peer has none.
    pub from_device_name: String,
    pub at_ms: i64,
}

/// One paired peer's replication state as the view carries it — 1:1 into
/// `ClusterReplicationDto` (never `None`: a peer without any exchange reads
/// `stale`, `0 pending`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterReplicationView {
    pub state: ReplicationState,
    pub pending_count: u32,
    pub last_converged_at_ms: Option<i64>,
    pub last_hlc: Option<ClusterHlcView>,
    pub last_replaced: Option<ClusterReplacedValueView>,
}

impl Default for ClusterReplicationView {
    fn default() -> Self {
        Self {
            state: ReplicationState::Stale,
            pending_count: 0,
            last_converged_at_ms: None,
            last_hlc: None,
            last_replaced: None,
        }
    }
}

/// The machine word of a replicated value key (plan §4.6): the ten `settings`
/// columns map to their DTO words, every other entity keeps its own id.
pub fn value_key_word(kind: EntityKind, entity_id: &str) -> String {
    if kind != EntityKind::Setting {
        return entity_id.to_string();
    }
    match entity_id {
        "ftp_w" => "ftp".to_string(),
        "ftp_is_default" => "ftpIsDefault".to_string(),
        "start_scale_n" => "startScaleN".to_string(),
        "control_mode" => "controlMode".to_string(),
        "audio_countdown" => "audioCountdown".to_string(),
        "audio_workout_end" => "audioWorkoutEnd".to_string(),
        "audio_notice" => "audioNotice".to_string(),
        "max_hr_bpm" => "maxHrBpm".to_string(),
        "max_hr_source" => "maxHrSource".to_string(),
        "athlete_name" => "athleteName".to_string(),
        other => other.to_string(),
    }
}

/// The `cluster_replication_replaced` row as the view carries it. `from_name`
/// is the paired peer's display name for `from_device_id` (the id itself when
/// the peer has no name).
pub fn replaced_value_view(
    replaced: &ReplacedValue,
    from_name: Option<&str>,
) -> ClusterReplacedValueView {
    ClusterReplacedValueView {
        key: replaced_key(replaced),
        old_value: replaced.old_value.clone(),
        new_value: replaced.new_value.clone(),
        from_device_id: replaced.from_device_id.clone(),
        from_device_name: from_name
            .map(str::to_string)
            .unwrap_or_else(|| replaced.from_device_id.clone()),
        at_ms: replaced.at_ms,
    }
}

/// The machine key word of a replaced row: for a setting the column word
/// (`ftp_w` → `ftp`), for anything else the entity id itself.
pub fn replaced_key(replaced: &ReplacedValue) -> String {
    let column = if replaced.key.is_empty() {
        replaced.entity_id.as_str()
    } else {
        replaced.key.as_str()
    };
    value_key_word(replaced.kind, column)
}

/// Map one peer's replication state to the view; `peer_name` is the paired
/// peer's display name (for `fromDeviceName`).
pub fn peer_replication_view(
    state: &PeerReplicationState,
    peer_name: &str,
) -> ClusterReplicationView {
    ClusterReplicationView {
        state: state.state,
        pending_count: state.pending_count,
        last_converged_at_ms: state.last_converged_at_ms,
        last_hlc: state.last_hlc.as_ref().map(|hlc| ClusterHlcView {
            phys_ms: hlc.phys_ms,
            logical: hlc.logical,
            device_short_id: short_id(&hlc.device_id),
        }),
        last_replaced: state
            .last_replaced
            .as_ref()
            .map(|replaced| replaced_value_view(replaced, Some(peer_name))),
    }
}

/// The one-line state word of a peer for the diagnostics log: the contract
/// word plus `pending` count (`current`, `pending 3`, `stale`, `blocked`).
pub fn replication_state_line(view: &ClusterReplicationView) -> String {
    match view.state {
        ReplicationState::Pending => format!("pending {}", view.pending_count),
        other => other.word().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::Hlc;

    fn state_with(replaced: Option<ReplacedValue>) -> PeerReplicationState {
        PeerReplicationState {
            device_id: "a41f0b2c3d4e5f60718293a4b5c6d7e8".to_string(),
            state: ReplicationState::Current,
            pending_count: 0,
            last_converged_at_ms: Some(1_798_342_697_318),
            last_hlc: Some(Hlc {
                phys_ms: 1_798_342_697_318,
                logical: 2,
                device_id: "9c1f0b2c3d4e5f60718293a4b5c6d8f3c".to_string(),
            }),
            last_replaced: replaced,
        }
    }

    #[test]
    fn the_view_maps_the_state_words_the_pending_count_and_the_hlc_short_id() {
        let view = peer_replication_view(&state_with(None), "Pixel 8");
        assert_eq!(view.state, ReplicationState::Current);
        assert_eq!(view.state.word(), "current");
        assert_eq!(view.pending_count, 0);
        assert_eq!(view.last_converged_at_ms, Some(1_798_342_697_318));
        let hlc = view.last_hlc.as_ref().expect("hlc present");
        assert_eq!(hlc.phys_ms, 1_798_342_697_318);
        assert_eq!(hlc.logical, 2);
        assert_eq!(hlc.device_short_id, "8f3c");
        assert!(view.last_replaced.is_none());
        assert_eq!(replication_state_line(&view), "current");

        let mut pending = view.clone();
        pending.state = ReplicationState::Pending;
        pending.pending_count = 3;
        assert_eq!(replication_state_line(&pending), "pending 3");
        assert_eq!(
            replication_state_line(&ClusterReplicationView::default()),
            "stale"
        );
    }

    #[test]
    fn a_replaced_setting_uses_the_machine_key_word_and_the_peer_name() {
        let replaced = ReplacedValue {
            kind: EntityKind::Setting,
            entity_id: "ftp_w".to_string(),
            key: "ftp_w".to_string(),
            old_value: "285".to_string(),
            new_value: "292".to_string(),
            from_device_id: "a41f0b2c3d4e5f60718293a4b5c6d7e8".to_string(),
            at_ms: 1_798_342_697_000,
        };
        let view = peer_replication_view(&state_with(Some(replaced)), "Pixel 8");
        let row = view.last_replaced.expect("replaced row");
        assert_eq!(row.key, "ftp");
        assert_eq!(row.old_value, "285");
        assert_eq!(row.new_value, "292");
        assert_eq!(row.from_device_id, "a41f0b2c3d4e5f60718293a4b5c6d7e8");
        assert_eq!(row.from_device_name, "Pixel 8");
        assert_eq!(row.at_ms, 1_798_342_697_000);
        // Without a peer name the id stands in.
        let bare = ReplacedValue {
            kind: EntityKind::Template,
            entity_id: "my-ramp".to_string(),
            key: "my-ramp".to_string(),
            old_value: "a".to_string(),
            new_value: "b".to_string(),
            from_device_id: "a41f".to_string(),
            at_ms: 1,
        };
        let unnamed = replaced_value_view(&bare, None);
        assert_eq!(unnamed.from_device_name, "a41f");
        assert_eq!(unnamed.key, "my-ramp");
    }

    #[test]
    fn every_settings_column_and_every_other_entity_has_a_machine_key_word() {
        for (column, word) in [
            ("ftp_w", "ftp"),
            ("ftp_is_default", "ftpIsDefault"),
            ("start_scale_n", "startScaleN"),
            ("control_mode", "controlMode"),
            ("audio_countdown", "audioCountdown"),
            ("audio_workout_end", "audioWorkoutEnd"),
            ("audio_notice", "audioNotice"),
            ("max_hr_bpm", "maxHrBpm"),
            ("max_hr_source", "maxHrSource"),
            ("athlete_name", "athleteName"),
        ] {
            assert_eq!(value_key_word(EntityKind::Setting, column), word);
        }
        assert_eq!(
            value_key_word(EntityKind::Template, "starter-steady"),
            "starter-steady"
        );
        assert_eq!(
            value_key_word(EntityKind::Planned, "w-1@2026-12-27"),
            "w-1@2026-12-27"
        );
        // A settings column that is not part of the ten keeps its own name.
        assert_eq!(
            value_key_word(EntityKind::Setting, "retention_policy"),
            "retention_policy"
        );
        // A replaced row without a key word falls back to its entity id.
        let bare_key = ReplacedValue {
            kind: EntityKind::Setting,
            entity_id: "ftp_w".to_string(),
            key: String::new(),
            old_value: "285".to_string(),
            new_value: "292".to_string(),
            from_device_id: "bb".to_string(),
            at_ms: 3,
        };
        assert_eq!(replaced_key(&bare_key), "ftp");
        assert_eq!(
            replaced_value_view(&bare_key, None).key,
            "ftp",
            "the fallback key word reaches the view"
        );
        let replaced = ReplacedValue {
            kind: EntityKind::Planned,
            entity_id: "w-1@2026-12-27".to_string(),
            key: "w-1@2026-12-27".to_string(),
            old_value: "a".to_string(),
            new_value: "b".to_string(),
            from_device_id: "bb".to_string(),
            at_ms: 2,
        };
        assert_eq!(
            replaced_value_view(&replaced, Some("Pixel 8")).key,
            "w-1@2026-12-27"
        );
    }
}
