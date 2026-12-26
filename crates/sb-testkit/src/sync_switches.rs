//! The sync-switch double and the shared `SyncSwitchesPort` contract (BE-53,
//! SYNC-16, D-V4-8).
//!
//! [`sync_switches_port_contract`] is the suite every adapter runs against its
//! real store (the SQLite adapter calls it from `tests/sync_switches_sqlite.rs`);
//! the test at the bottom runs the same suite against
//! [`InMemorySyncSwitches`], so the double and the adapter cannot drift apart
//! without failing a test.

use std::collections::HashMap;

use sb_ports::{PortError, SyncDestination, SyncSwitchKind, SyncSwitches, SyncSwitchesPort};

/// In-memory `SyncSwitchesPort` double: a missing destination reads as all off
/// and each switch flips independently, with no I/O.
#[derive(Debug, Clone, Default)]
pub struct InMemorySyncSwitches {
    by_destination: HashMap<SyncDestination, SyncSwitches>,
}

impl InMemorySyncSwitches {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SyncSwitchesPort for InMemorySyncSwitches {
    fn sync_switches(&self, destination: SyncDestination) -> Result<SyncSwitches, PortError> {
        Ok(self
            .by_destination
            .get(&destination)
            .copied()
            .unwrap_or(SyncSwitches::ALL_OFF))
    }

    fn set_sync_switch(
        &mut self,
        destination: SyncDestination,
        kind: SyncSwitchKind,
        enabled: bool,
    ) -> Result<SyncSwitches, PortError> {
        let entry = self.by_destination.entry(destination).or_default();
        entry.set(kind, enabled);
        Ok(*entry)
    }
}

/// The `SyncSwitchesPort` contract (SYNC-16, D-V4-8, BE-53).
///
/// `fresh` returns a new store in its fresh-install state — for the adapter, a
/// new database file; for the testkit, an empty [`InMemorySyncSwitches`].
pub fn sync_switches_port_contract(mut fresh: impl FnMut() -> Box<dyn SyncSwitchesPort>) {
    // 1. A fresh store reads all four off for every destination (SYNC-16).
    {
        let port = fresh();
        for destination in SyncDestination::EVERY {
            let switches = port
                .sync_switches(destination)
                .expect("a fresh store reads its switches");
            assert_eq!(
                switches,
                SyncSwitches::ALL_OFF,
                "{}: all four switches are off at first run",
                destination.word()
            );
            for kind in SyncSwitchKind::ALL {
                assert!(
                    !switches.is_on(kind),
                    "{} must be off at first run",
                    kind.word()
                );
            }
        }
    }

    // 2. Each switch persists independently and the other three are unchanged.
    {
        let mut port = fresh();
        let mut expected = SyncSwitches::ALL_OFF;
        for kind in SyncSwitchKind::ALL {
            let returned = port
                .set_sync_switch(SyncDestination::Intervals, kind, true)
                .unwrap_or_else(|error| panic!("turn {} on: {error}", kind.word()));
            expected.set(kind, true);
            assert_eq!(
                returned,
                expected,
                "turning {} on changes only that switch",
                kind.word()
            );
            let stored = port
                .sync_switches(SyncDestination::Intervals)
                .expect("reload after switching on");
            assert_eq!(stored, expected);
            for other in SyncSwitchKind::ALL {
                assert_eq!(
                    stored.is_on(other),
                    expected.is_on(other),
                    "after turning {} on, {} has the expected value",
                    kind.word(),
                    other.word()
                );
            }
        }

        // Turning each switch off again also changes only that one.
        for kind in SyncSwitchKind::ALL {
            let returned = port
                .set_sync_switch(SyncDestination::Intervals, kind, false)
                .unwrap_or_else(|error| panic!("turn {} off: {error}", kind.word()));
            expected.set(kind, false);
            assert_eq!(
                returned,
                expected,
                "turning {} off changes only that switch",
                kind.word()
            );
            assert_eq!(
                port.sync_switches(SyncDestination::Intervals)
                    .expect("reload after switching off"),
                expected
            );
        }
    }

    // 3. Writing the stored value again is idempotent.
    {
        let mut port = fresh();
        let first = port
            .set_sync_switch(SyncDestination::Intervals, SyncSwitchKind::RideUpload, true)
            .expect("turn ride upload on");
        let second = port
            .set_sync_switch(SyncDestination::Intervals, SyncSwitchKind::RideUpload, true)
            .expect("turn ride upload on again");
        assert_eq!(first, second);
        assert_eq!(
            second,
            SyncSwitches::ALL_OFF.with(SyncSwitchKind::RideUpload, true)
        );
    }

    // 4. An invalid destination or switch word is a loud `PortError::Store`.
    {
        let err = SyncDestination::from_word("wahoo").expect_err("invalid destination word");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
        let err = SyncSwitchKind::from_word("rideupload").expect_err("invalid switch word");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_memory_sync_switches_pass_the_port_contract() {
        sync_switches_port_contract(|| Box::new(InMemorySyncSwitches::new()));
    }
}
