//! The credential record and rotation (BE-61, SYNC-09, D-V4-12, Q41 = a,
//! Q42 = a).
//!
//! The store keeps only the keystore reference and the key's last four
//! characters ([`SyncCredentialsPort`]); the key itself lives **only** in the
//! OS keystore ([`SecretPort`]) under `statsbiker.sync.<destination>`. This
//! module is the one place that pairs the two:
//!
//! * [`set_credential`] — save or rotate the key. `SecretPort::availability()`
//!   must be `Available` (Q41 = a: with no keystore, the key is not saved and
//!   nothing is written; a non-retryable refusal), the key is stored in the
//!   keystore under [`credential_reference`], then the record is saved with
//!   `last_four` = the key's last four characters and state `saved`. A key
//!   shorter than four characters is refused non-retryably and writes nothing.
//!   Rotation is the same call: the keystore entry is replaced under the same
//!   reference and the record is overwritten; the queue rows and every ride
//!   stay, so the next run uploads with the new key and the same `external_id`
//!   (SYNC-09, no duplicate).
//! * [`credential_state`] — the credential surface's answer: the stored state
//!   word (`none`, `saved` or `rejected`) and the last four characters. A
//!   restored record without its keystore entry (or a machine with no
//!   keystore) reads `none` — the key is asked for again (D-V4-12).
//! * [`mark_rejected`] — persist the `rejected` word after a 401/403
//!   ([`crate::run_due`] reports the refusal; the caller records it here).
//! * [`sync_disconnect`] — `Disconnect` (Q42 = a, SYNC-16): deletes the stored
//!   key from the keystore, clears the credential record and returns all four
//!   switches to off. Every ride, queue row and audit row stays; no request
//!   is made and reconnecting needs the key again.
//!
//! Nothing here returns, prints or stores the key: [`CredentialView`] carries
//! the state word and the last four characters only, and no adapter type
//! appears — both the keystore and the record are ports.

use sb_ports::{
    KeystoreAvailability, PortError, Secret, SecretPort, SyncCredentialRecord, SyncCredentialState,
    SyncCredentialsPort, SyncDestination, SyncSwitchKind, SyncSwitchesPort,
};

use crate::error::AppError;

/// The one destination of the RC-11 contract (D-V4-2, Q43 = a): Intervals.icu.
/// The credential record, the switches row and the keepsake reference of every
/// other destination (`strava`, BE-80) go through the `_for` forms below; the
/// single-destination commands of this build answer this one.
const DESTINATION: SyncDestination = SyncDestination::Intervals;

/// The keystore reference of `destination` (D-V4-12):
/// `statsbiker.sync.<destination>`.
pub fn credential_reference(destination: SyncDestination) -> String {
    sb_ports::credential_reference(destination.word())
}

/// What the credential surface shows for the destination: the state word
/// (`none`, `saved` or `rejected`) and the key's last four characters — never
/// the key (D-V4-12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialView {
    /// The contract's credential state word.
    pub state: SyncCredentialState,
    /// The last four characters while a usable credential is stored; `None`
    /// while the state is `none`.
    pub last_four: Option<String>,
}

impl CredentialView {
    /// No credential is usable for the destination (`state: none`).
    pub fn none() -> Self {
        Self {
            state: SyncCredentialState::None,
            last_four: None,
        }
    }

    /// The contract's `saved` flag: a credential record is stored and usable
    /// (`state != none`).
    pub fn saved(&self) -> bool {
        self.state != SyncCredentialState::None
    }

    /// Project one stored record onto the view (the absence of a record is
    /// [`CredentialView::none`]).
    fn from_record(record: &SyncCredentialRecord) -> Self {
        match record.state {
            SyncCredentialState::Saved => Self {
                state: SyncCredentialState::Saved,
                last_four: Some(record.last_four.clone()),
            },
            SyncCredentialState::Rejected => Self {
                state: SyncCredentialState::Rejected,
                last_four: Some(record.last_four.clone()),
            },
            SyncCredentialState::None => Self::none(),
        }
    }
}

/// Save or rotate the destination's API key (BE-61, SYNC-09, Q41 = a,
/// D-V4-12).
///
/// The key must be at least four characters (a shorter key is the
/// non-retryable [`AppError::ApiKeyTooShort`] and writes nothing). The
/// keystore must be available (else the non-retryable
/// [`PortError::SecretUnavailable`] and nothing is written — no plain-text
/// fallback, Q41 = a). The key is stored in the keystore under
/// [`credential_reference`] first, then the record (the reference, the last
/// four characters and `now_ms`, state `saved`) is saved; replacing a stored
/// key is the same call and leaves the queue rows untouched. Answers the
/// resulting view (`saved` with the new last four).
pub fn set_credential(
    secrets: &mut dyn SecretPort,
    records: &mut dyn SyncCredentialsPort,
    api_key: &Secret,
    now_ms: i64,
) -> Result<CredentialView, AppError> {
    set_credential_for(DESTINATION, secrets, records, api_key, now_ms)
}

/// Save or rotate `destination`'s key (BE-61, BE-80, SYNC-09, Q41 = a,
/// D-V4-12): the destination parameter of [`set_credential`] — the key is
/// stored in the keystore under `statsbiker.sync.<destination>` and the
/// record is saved for that destination. Every destination has its own key
/// and its own reference.
pub fn set_credential_for(
    destination: SyncDestination,
    secrets: &mut dyn SecretPort,
    records: &mut dyn SyncCredentialsPort,
    api_key: &Secret,
    now_ms: i64,
) -> Result<CredentialView, AppError> {
    let Some(last_four) = last_four_characters(api_key.expose()) else {
        return Err(AppError::ApiKeyTooShort);
    };
    if secrets.availability() != KeystoreAvailability::Available {
        return Err(AppError::Port(PortError::SecretUnavailable));
    }
    let reference = credential_reference(destination);
    secrets.store(&reference, api_key)?;
    let record = records.save_credential_record(destination, &reference, &last_four, now_ms)?;
    Ok(CredentialView::from_record(&record))
}

/// Read the destination's credential state (BE-61, SYNC-09, D-V4-12): the
/// stored record checked against the keystore.
///
/// No record reads `none`. A record whose keystore is unavailable or whose
/// key is no longer in the keystore reads `none` too — a restored reference
/// without its key asks for the key again (D-V4-12, Q41 = a). Otherwise the
/// record's state word (`saved` or `rejected`) and last four characters are
/// answered.
pub fn credential_state(
    records: &dyn SyncCredentialsPort,
    secrets: &dyn SecretPort,
) -> Result<CredentialView, AppError> {
    credential_state_for(DESTINATION, records, secrets)
}

/// [`credential_state`] for any destination (BE-80, SYNC-11): the stored
/// record of `destination` checked against the keystore.
pub fn credential_state_for(
    destination: SyncDestination,
    records: &dyn SyncCredentialsPort,
    secrets: &dyn SecretPort,
) -> Result<CredentialView, AppError> {
    let Some(record) = records.credential_record(destination)? else {
        return Ok(CredentialView::none());
    };
    if secrets.availability() != KeystoreAvailability::Available {
        return Ok(CredentialView::none());
    }
    match secrets.read(&record.secret_ref) {
        Ok(Some(_key)) => Ok(CredentialView::from_record(&record)),
        Ok(None) => Ok(CredentialView::none()),
        Err(PortError::SecretUnavailable) => Ok(CredentialView::none()),
        Err(error) => Err(AppError::Port(error)),
    }
}

/// Persist the `rejected` credential word after a 401/403 (BE-61, SYNC-09,
/// D-V4-10): turns the stored record's state `rejected` and answers the
/// resulting view. The next run makes no request until a key is set with
/// [`set_credential`]. A destination with no credential record is a loud,
/// permanent [`PortError::Store`].
pub fn mark_rejected(records: &mut dyn SyncCredentialsPort) -> Result<CredentialView, AppError> {
    mark_rejected_for(DESTINATION, records)
}

/// [`mark_rejected`] for any destination (BE-80, SYNC-11): the refused key of
/// `destination` turns that destination's credential record `rejected` and
/// stops that destination's queue.
pub fn mark_rejected_for(
    destination: SyncDestination,
    records: &mut dyn SyncCredentialsPort,
) -> Result<CredentialView, AppError> {
    let record = records.mark_rejected(destination)?;
    Ok(CredentialView::from_record(&record))
}

/// `Disconnect` (Q42 = a, SYNC-16): delete the stored key from the keystore,
/// clear the credential record and return all four sync switches to off.
///
/// The destination's keystore entry (`statsbiker.sync.<destination>`) is
/// deleted first — when the keystore reports `Unavailable` there is no stored
/// key to delete (Q41 = a, no plain-text fallback) and the local half still
/// clears, so the athlete is never stuck connected by an absent keystore. A
/// keystore that is available and refuses the delete aborts before anything
/// changes. Then the credential record is cleared and each of the four
/// switches is written off through [`SyncSwitchesPort`]. Nothing else is
/// touched: every ride, every queue row and every audit row stays, nothing is
/// deleted remotely, no request is made and reconnecting needs the key again
/// (rides queued while disconnected upload when `ride upload` is back on and
/// the key is set again). Answers the credential view (`none`).
pub fn sync_disconnect(
    secrets: &mut dyn SecretPort,
    records: &mut dyn SyncCredentialsPort,
    switches: &mut dyn SyncSwitchesPort,
) -> Result<CredentialView, AppError> {
    sync_disconnect_for(DESTINATION, secrets, records, switches)
}

/// [`sync_disconnect`] for any destination (SYNC-16, #455): delete
/// `destination`'s keystore entry, clear that destination's credential record
/// and return that destination's four switches to off. Every other
/// destination's credential and switches stay untouched; every ride, queue row
/// and audit row stays for every destination.
pub fn sync_disconnect_for(
    destination: SyncDestination,
    secrets: &mut dyn SecretPort,
    records: &mut dyn SyncCredentialsPort,
    switches: &mut dyn SyncSwitchesPort,
) -> Result<CredentialView, AppError> {
    let reference = credential_reference(destination);
    match secrets.delete(&reference) {
        Ok(()) => {}
        // Q41 = a: without a keystore no key is stored there and none can be
        // deleted; the record and the switches still clear.
        Err(PortError::SecretUnavailable) => {}
        Err(error) => return Err(AppError::Port(error)),
    }
    records.clear_credential_record(destination)?;
    for kind in SyncSwitchKind::ALL {
        switches.set_sync_switch(destination, kind, false)?;
    }
    Ok(CredentialView::none())
}

/// The last four **characters** of the key (not bytes: a non-ASCII key keeps
/// four characters), or `None` when the key is shorter than four characters.
fn last_four_characters(key: &str) -> Option<String> {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() < 4 {
        return None;
    }
    Some(chars[chars.len() - 4..].iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync_run::CREDENTIAL_REFERENCE;

    #[test]
    fn the_reference_is_the_one_statsbiker_sync_reference_and_the_last_four_counts_characters() {
        assert_eq!(credential_reference(DESTINATION), CREDENTIAL_REFERENCE);
        assert_eq!(
            credential_reference(DESTINATION),
            "statsbiker.sync.intervals"
        );
        for destination in SyncDestination::ALL {
            assert_eq!(
                credential_reference(destination),
                format!("statsbiker.sync.{}", destination.word())
            );
        }

        assert_eq!(
            last_four_characters("test-key-not-real").as_deref(),
            Some("real")
        );
        assert_eq!(
            last_four_characters("test-key-äöü").as_deref(),
            Some("-äöü"),
            "the rule counts characters, not bytes"
        );
        assert_eq!(last_four_characters("abcd").as_deref(), Some("abcd"));
        assert_eq!(last_four_characters("abc"), None);
        assert_eq!(last_four_characters("äöü"), None);
        assert_eq!(last_four_characters(""), None);
    }

    #[test]
    fn a_view_without_a_credential_is_not_saved_and_none_carries_no_last_four() {
        let none = CredentialView::none();
        assert_eq!(none.state, SyncCredentialState::None);
        assert_eq!(none.last_four, None);
        assert!(!none.saved());
        let saved = CredentialView {
            state: SyncCredentialState::Saved,
            last_four: Some("7f2a".to_string()),
        };
        assert!(saved.saved());
        let debug = format!("{saved:?}");
        assert!(!debug.contains("test-key-not-real"), "{debug}");
    }
}
