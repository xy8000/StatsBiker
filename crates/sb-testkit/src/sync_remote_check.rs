//! The remote-check cadence stamp double and the shared
//! `SyncRemoteCheckPort` contract (BE-65 follow-up, SYNC-05).
//!
//! [`sync_remote_check_port_contract`] is the suite every adapter runs against
//! its real store (the SQLite adapter calls it from
//! `tests/sync_remote_check_sqlite.rs`); the test at the bottom runs the same
//! suite against [`InMemorySyncRemoteCheck`], so the double and the adapter
//! cannot drift apart without failing a test.

use std::collections::HashMap;

use sb_ports::{PortError, SyncDestination, SyncRemoteCheckPort};

/// In-memory `SyncRemoteCheckPort` double: a missing destination reads as
/// `None` (no pass yet) and a write replaces the stored instant, with no I/O.
#[derive(Debug, Clone, Default)]
pub struct InMemorySyncRemoteCheck {
    by_destination: HashMap<SyncDestination, i64>,
}

impl InMemorySyncRemoteCheck {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SyncRemoteCheckPort for InMemorySyncRemoteCheck {
    fn remote_check_last_checked_at(
        &self,
        destination: SyncDestination,
    ) -> Result<Option<i64>, PortError> {
        Ok(self.by_destination.get(&destination).copied())
    }

    fn record_remote_check(
        &mut self,
        destination: SyncDestination,
        at_ms: i64,
    ) -> Result<i64, PortError> {
        self.by_destination.insert(destination, at_ms);
        Ok(at_ms)
    }
}

/// The `SyncRemoteCheckPort` contract (SYNC-05, BE-65 follow-up).
///
/// `fresh` returns a new store in its fresh-install state — for the adapter, a
/// new database file; for the testkit, an empty [`InMemorySyncRemoteCheck`].
pub fn sync_remote_check_port_contract(mut fresh: impl FnMut() -> Box<dyn SyncRemoteCheckPort>) {
    // 1. A fresh store has no pass yet for every destination (`None` — the
    //    first run checks, BE-65's `remote_check_due(None, now)` rule).
    {
        let port = fresh();
        for destination in SyncDestination::ALL {
            assert_eq!(
                port.remote_check_last_checked_at(destination)
                    .expect("a fresh store reads its stamp"),
                None,
                "{}: no pass has run yet",
                destination.word()
            );
        }
    }

    // 2. A recorded instant reads back; a later pass replaces it.
    {
        let mut port = fresh();
        let stored = port
            .record_remote_check(SyncDestination::Intervals, 1_000)
            .expect("record a pass");
        assert_eq!(stored, 1_000, "the write answers the stored instant");
        assert_eq!(
            port.remote_check_last_checked_at(SyncDestination::Intervals)
                .expect("reload after recording"),
            Some(1_000)
        );
        let replaced = port
            .record_remote_check(SyncDestination::Intervals, 3_600_000)
            .expect("record a later pass");
        assert_eq!(replaced, 3_600_000);
        assert_eq!(
            port.remote_check_last_checked_at(SyncDestination::Intervals)
                .expect("reload after replacing"),
            Some(3_600_000),
            "the later instant replaces the earlier one"
        );
    }

    // 3. Recording the same instant again is idempotent.
    {
        let mut port = fresh();
        let first = port
            .record_remote_check(SyncDestination::Intervals, 5_000)
            .expect("record a pass");
        let second = port
            .record_remote_check(SyncDestination::Intervals, 5_000)
            .expect("record the same pass again");
        assert_eq!(first, second);
        assert_eq!(
            port.remote_check_last_checked_at(SyncDestination::Intervals)
                .expect("reload"),
            Some(5_000)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_memory_sync_remote_check_passes_the_port_contract() {
        sync_remote_check_port_contract(|| Box::new(InMemorySyncRemoteCheck::new()));
    }
}
