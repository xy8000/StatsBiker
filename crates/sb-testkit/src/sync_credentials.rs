//! The sync-credentials double and the shared `SyncCredentialsPort` contract
//! (BE-61, SYNC-09, D-V4-12).
//!
//! [`sync_credentials_port_contract`] is the suite every adapter runs against
//! its real store (the SQLite adapter calls it from
//! `tests/sync_credentials_sqlite.rs`); the test at the bottom runs the same
//! suite against [`InMemorySyncCredentials`], so the double and the adapter
//! cannot drift apart without failing a test. The double mirrors the SQLite
//! adapter's rules: no row is `None` (`state: none`), a save is an upsert with
//! state `saved`, `mark_rejected` flips the state and keeps the reference, the
//! last four and the saved instant, `clear_credential_record` deletes the row
//! and is a no-op on an absent row, and an invalid `last_four` or empty
//! reference is a loud, permanent `PortError::Store`. It never holds a key.

use std::collections::HashMap;

use sb_ports::{
    PortError, SyncCredentialRecord, SyncCredentialState, SyncCredentialsPort, SyncDestination,
};

/// In-memory `SyncCredentialsPort` double, with no I/O.
#[derive(Debug, Default, Clone)]
pub struct InMemorySyncCredentials {
    by_destination: HashMap<SyncDestination, SyncCredentialRecord>,
}

impl InMemorySyncCredentials {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SyncCredentialsPort for InMemorySyncCredentials {
    fn credential_record(
        &self,
        destination: SyncDestination,
    ) -> Result<Option<SyncCredentialRecord>, PortError> {
        Ok(self.by_destination.get(&destination).cloned())
    }

    fn save_credential_record(
        &mut self,
        destination: SyncDestination,
        secret_ref: &str,
        last_four: &str,
        at_ms: i64,
    ) -> Result<SyncCredentialRecord, PortError> {
        if secret_ref.is_empty() {
            return Err(PortError::Store(
                "sync_credentials.secret_ref must not be empty".to_string(),
            ));
        }
        let length = last_four.chars().count();
        if length != 4 {
            return Err(PortError::Store(format!(
                "sync_credentials.last_four must be exactly 4 characters, got {length}"
            )));
        }
        let record = SyncCredentialRecord {
            destination,
            secret_ref: secret_ref.to_string(),
            last_four: last_four.to_string(),
            saved_at_ms: at_ms,
            state: SyncCredentialState::Saved,
        };
        self.by_destination.insert(destination, record.clone());
        Ok(record)
    }

    fn mark_rejected(
        &mut self,
        destination: SyncDestination,
    ) -> Result<SyncCredentialRecord, PortError> {
        let Some(record) = self.by_destination.get_mut(&destination) else {
            return Err(PortError::Store(format!(
                "sync credentials: no credential record for destination {}",
                destination.word()
            )));
        };
        record.state = SyncCredentialState::Rejected;
        Ok(record.clone())
    }

    fn clear_credential_record(&mut self, destination: SyncDestination) -> Result<(), PortError> {
        self.by_destination.remove(&destination);
        Ok(())
    }
}

/// The `SyncCredentialsPort` contract (BE-61, SYNC-09, D-V4-12).
///
/// `fresh` returns a new store in its fresh-install state — for the adapter, a
/// new database file; for the testkit, an empty [`InMemorySyncCredentials`].
pub fn sync_credentials_port_contract(mut fresh: impl FnMut() -> Box<dyn SyncCredentialsPort>) {
    let destination = SyncDestination::Intervals;
    let reference = "statsbiker.sync.intervals";

    // 1. A fresh store reads no credential record (`state: none`).
    {
        let port = fresh();
        assert_eq!(
            port.credential_record(destination).unwrap(),
            None,
            "a fresh store reads no credential record"
        );
    }

    // 2. Save writes the reference, the last four characters, the instant and
    //    state `saved`; the record reads back.
    {
        let mut port = fresh();
        let saved = port
            .save_credential_record(destination, reference, "7f2a", 1_000)
            .expect("save a credential record");
        assert_eq!(
            saved,
            SyncCredentialRecord {
                destination,
                secret_ref: reference.to_string(),
                last_four: "7f2a".to_string(),
                saved_at_ms: 1_000,
                state: SyncCredentialState::Saved,
            }
        );
        assert_eq!(port.credential_record(destination).unwrap(), Some(saved));
    }

    // 3. Rotation is the same call: the record is replaced under the same
    //    destination and is `saved` again.
    {
        let mut port = fresh();
        port.save_credential_record(destination, reference, "7f2a", 1_000)
            .unwrap();
        let rotated = port
            .save_credential_record(destination, reference, "9f3c", 2_000)
            .expect("rotate the credential record");
        assert_eq!(rotated.last_four, "9f3c");
        assert_eq!(rotated.saved_at_ms, 2_000);
        assert_eq!(rotated.state, SyncCredentialState::Saved);
        assert_eq!(rotated.secret_ref, reference);
        assert_eq!(port.credential_record(destination).unwrap(), Some(rotated));
    }

    // 4. `mark_rejected` flips the state and keeps the reference, the last
    //    four and the saved instant; a destination with no record is a loud,
    //    permanent store error.
    {
        let mut port = fresh();
        port.save_credential_record(destination, reference, "7f2a", 1_000)
            .unwrap();
        let rejected = port
            .mark_rejected(destination)
            .expect("mark the credential rejected");
        assert_eq!(rejected.state, SyncCredentialState::Rejected);
        assert_eq!(rejected.secret_ref, reference);
        assert_eq!(rejected.last_four, "7f2a");
        assert_eq!(rejected.saved_at_ms, 1_000);
        assert_eq!(port.credential_record(destination).unwrap(), Some(rejected));

        // Saving a key again clears `rejected` (the state is `saved`).
        let resaved = port
            .save_credential_record(destination, reference, "1234", 3_000)
            .expect("a new key resumes the record");
        assert_eq!(resaved.state, SyncCredentialState::Saved);
        assert_eq!(resaved.last_four, "1234");

        let empty = fresh();
        let err = {
            let mut empty = empty;
            empty
                .mark_rejected(destination)
                .expect_err("no record to reject")
        };
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
        assert!(
            err.to_string().contains(destination.word()),
            "the error names the destination: {err}"
        );
    }

    // 5. `clear_credential_record` deletes the record; a second clear and a
    //    clear on a fresh store are no-ops.
    {
        let mut port = fresh();
        port.clear_credential_record(destination)
            .expect("clearing a fresh store is a no-op");
        port.save_credential_record(destination, reference, "7f2a", 1_000)
            .unwrap();
        port.clear_credential_record(destination)
            .expect("clear the record");
        assert_eq!(port.credential_record(destination).unwrap(), None);
        port.clear_credential_record(destination)
            .expect("clearing an absent record is a no-op");
    }

    // 6. Invalid arguments are loud, permanent store errors and change nothing.
    {
        let mut port = fresh();
        port.save_credential_record(destination, reference, "7f2a", 1_000)
            .unwrap();
        for last_four in ["abc", "abcde", "äöü", ""] {
            let err = port
                .save_credential_record(destination, reference, last_four, 2_000)
                .expect_err("last_four must be exactly four characters");
            assert!(matches!(err, PortError::Store(_)), "got {err:?}");
            assert!(err.is_permanent());
        }
        let err = port
            .save_credential_record(destination, "", "7f2a", 2_000)
            .expect_err("an empty reference is refused");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
        let kept = port
            .credential_record(destination)
            .unwrap()
            .expect("the refused writes left the record as it was");
        assert_eq!(kept.last_four, "7f2a");
        assert_eq!(kept.saved_at_ms, 1_000);
    }

    // 7. A `last_four` of four non-ASCII characters (four characters, more
    //    than four bytes) is accepted: the rule counts characters.
    {
        let mut port = fresh();
        let saved = port
            .save_credential_record(destination, reference, "-äöü", 1_000)
            .expect("four non-ASCII characters are four characters");
        assert_eq!(saved.last_four, "-äöü");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_memory_sync_credentials_pass_the_port_contract() {
        sync_credentials_port_contract(|| Box::new(InMemorySyncCredentials::new()));
    }
}
