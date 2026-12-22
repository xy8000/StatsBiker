//! The sync vocabulary the core owns (SYNC-01, SYNC-03, BE-56, D-V4-7).
//!
//! One rule lives here because two layers need the same answer and cannot be
//! allowed to disagree: the **stable `external_id`** a destination sees for a
//! ride, `statsbiker:<ride id>`. It is derived from the ride id alone, so a
//! retry, a restart and a second trigger all send the same id and the
//! destination answers "already synced" instead of creating a second activity
//! (SYNC-01, SYNC-03). The upload use case builds it from this function and
//! `sb-adapter-sync::external_id` re-exports it — one definition, no copy.
//!
//! The rule is pure: no I/O, no clock, no host name. Two clients uploading the
//! same stored ride name it the same way.

use crate::ride::RideId;

/// The namespace every uploaded ride's external id starts with. The colon is
/// part of the prefix: `statsbiker:<ride id>` never collides with another
/// client's plain ride ids.
pub const EXTERNAL_ID_PREFIX: &str = "statsbiker:";

/// The stored sync state word of one (ride, destination) (D-V4-9, BE-58,
/// SYNC-02, SYNC-07): `queued`, `uploading`, `synced`, `conflict` or
/// `failed`.
///
/// This is the one enum behind the queue row and the ride's per-destination
/// state row: the same five CHECK words of migration 0021. The
/// destination-level word `notConfigured` is the absence of a stored row, not
/// a stored value: a ride with no state row has never been queued. The
/// transition rules (BE-60) and the ride-level five-word history vocabulary
/// (PLT-05) build on this enum; neither is a second definition of the stored
/// words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncState {
    /// Waiting for its next attempt (or for the runner to pick it up).
    Queued,
    /// An upload attempt is in flight.
    Uploading,
    /// The destination holds the ride.
    Synced,
    /// The remote copy differs or is gone (BE-65).
    Conflict,
    /// The last attempt failed; `next_attempt_at_ms` says whether it retries.
    Failed,
}

impl SyncState {
    /// Every stored state word, in the order the contract lists them.
    pub const ALL: [SyncState; 5] = [
        SyncState::Queued,
        SyncState::Uploading,
        SyncState::Synced,
        SyncState::Conflict,
        SyncState::Failed,
    ];

    /// The stored/wire word: `queued`, `uploading`, `synced`, `conflict` or
    /// `failed`.
    pub const fn word(self) -> &'static str {
        match self {
            SyncState::Queued => "queued",
            SyncState::Uploading => "uploading",
            SyncState::Synced => "synced",
            SyncState::Conflict => "conflict",
            SyncState::Failed => "failed",
        }
    }

    /// Parse the stored/wire word back; any other value is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "queued" => Some(SyncState::Queued),
            "uploading" => Some(SyncState::Uploading),
            "synced" => Some(SyncState::Synced),
            "conflict" => Some(SyncState::Conflict),
            "failed" => Some(SyncState::Failed),
            _ => None,
        }
    }
}

/// Why a ride is in conflict with its remote copy (D-V4-9, RC-11, BE-58): the
/// remote copy was edited (`remoteEdited`) or is gone (`remoteMissing`).
///
/// The stored words of the conflict record (BE-65, migration 0023). BE-58's
/// `record_conflict` stores the conflict state and, for `remoteMissing`, the
/// `remote_missing` flag on the per-ride state row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncConflictReason {
    /// The remote activity still exists and its metadata differs.
    RemoteEdited,
    /// The remote activity is gone (404).
    RemoteMissing,
}

impl SyncConflictReason {
    /// Every conflict reason word, in the order the contract lists them.
    pub const ALL: [SyncConflictReason; 2] = [
        SyncConflictReason::RemoteEdited,
        SyncConflictReason::RemoteMissing,
    ];

    /// The stored/wire word: `remoteEdited` or `remoteMissing`.
    pub const fn word(self) -> &'static str {
        match self {
            SyncConflictReason::RemoteEdited => "remoteEdited",
            SyncConflictReason::RemoteMissing => "remoteMissing",
        }
    }

    /// Parse the stored/wire word back; any other value is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "remoteEdited" => Some(SyncConflictReason::RemoteEdited),
            "remoteMissing" => Some(SyncConflictReason::RemoteMissing),
            _ => None,
        }
    }
}

/// The stable external id a destination sees for `ride` (SYNC-01, SYNC-03,
/// D-V4-7): `statsbiker:<ride id>`.
///
/// Derived from the ride id alone — the same ride answers the same id across
/// retries, restarts and a second upload trigger, which is what makes an
/// upload idempotent at the destination.
pub fn external_id(ride: &RideId) -> String {
    format!("{EXTERNAL_ID_PREFIX}{}", ride.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_id_is_the_namespaced_ride_id_and_stable_across_calls() {
        let ride = RideId::new("ride-0001").unwrap();
        assert_eq!(external_id(&ride), "statsbiker:ride-0001");
        assert!(external_id(&ride).starts_with(EXTERNAL_ID_PREFIX));
        assert_eq!(external_id(&ride), external_id(&ride.clone()));
    }

    #[test]
    fn two_rides_never_share_an_external_id() {
        let a = RideId::new("ride-1797444000000").unwrap();
        let b = RideId::new("ride-1797444000001").unwrap();
        assert_eq!(external_id(&a), "statsbiker:ride-1797444000000");
        assert_eq!(external_id(&b), "statsbiker:ride-1797444000001");
        assert_ne!(external_id(&a), external_id(&b));
    }

    #[test]
    fn sync_states_round_trip_through_their_stored_words() {
        let words: Vec<&str> = SyncState::ALL.iter().map(|state| state.word()).collect();
        assert_eq!(
            words,
            ["queued", "uploading", "synced", "conflict", "failed"]
        );
        for state in SyncState::ALL {
            assert_eq!(SyncState::parse(state.word()), Some(state));
        }
        assert_eq!(SyncState::parse("notConfigured"), None);
        assert_eq!(
            SyncState::parse("localOnly"),
            None,
            "the ride word is not a stored state"
        );
        assert_eq!(
            SyncState::parse("Queued"),
            None,
            "the words are lower-case literals"
        );
    }

    #[test]
    fn conflict_reasons_round_trip_through_their_stored_words() {
        let words: Vec<&str> = SyncConflictReason::ALL
            .iter()
            .map(|reason| reason.word())
            .collect();
        assert_eq!(words, ["remoteEdited", "remoteMissing"]);
        for reason in SyncConflictReason::ALL {
            assert_eq!(SyncConflictReason::parse(reason.word()), Some(reason));
        }
        assert_eq!(SyncConflictReason::parse("remote_edited"), None);
        assert_eq!(SyncConflictReason::parse("edited"), None);
    }
}
