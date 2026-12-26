//! The athlete-value double and the shared `SyncAthleteValuesPort` contract
//! (SYNC-15, NFR-45, BE-84).
//!
//! [`athlete_values_port_contract`] is the suite every adapter runs against its
//! real store (the SQLite adapter calls it from
//! `tests/sync_athlete_values_sqlite.rs`); the test at the bottom runs the same
//! suite against [`InMemoryAthleteValues`], so the double and the adapter
//! cannot drift apart without failing a test.

use std::collections::HashMap;

use sb_domain::Watt;
use sb_ports::{
    AthleteValueDirection, AthleteValueProposal, AthleteValueRecord, AthleteValueSource, PortError,
    SyncAthleteValuesPort, SyncDestination,
};

/// One destination's rows in the in-memory double.
#[derive(Debug, Clone, Default)]
struct Row {
    direction: AthleteValueDirection,
    record: Option<(Watt, AthleteValueSource, i64)>,
    pushed: Option<(Watt, i64)>,
    proposal: Option<AthleteValueProposal>,
}

/// In-memory `SyncAthleteValuesPort` double: a destination with no row reads
/// `off` with no record and no proposal, and every write answers the stored
/// row like the SQLite adapter does.
#[derive(Debug, Clone, Default)]
pub struct InMemoryAthleteValues {
    rows: HashMap<SyncDestination, Row>,
}

/// The record of one destination's row, when it has one.
fn record_of(destination: SyncDestination, row: &Row) -> Option<AthleteValueRecord> {
    let (ftp_w, source, at_ms) = row.record?;
    Some(AthleteValueRecord {
        destination,
        ftp_w,
        source,
        at_ms,
        pushed_ftp_w: row.pushed.map(|(ftp, _)| ftp),
        pushed_at_ms: row.pushed.map(|(_, at)| at),
    })
}

impl InMemoryAthleteValues {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SyncAthleteValuesPort for InMemoryAthleteValues {
    fn athlete_value_direction(
        &self,
        destination: SyncDestination,
    ) -> Result<AthleteValueDirection, PortError> {
        Ok(self
            .rows
            .get(&destination)
            .map(|row| row.direction)
            .unwrap_or_default())
    }

    fn set_athlete_value_direction(
        &mut self,
        destination: SyncDestination,
        direction: AthleteValueDirection,
    ) -> Result<AthleteValueDirection, PortError> {
        self.rows.entry(destination).or_default().direction = direction;
        self.athlete_value_direction(destination)
    }

    fn athlete_value_record(
        &self,
        destination: SyncDestination,
    ) -> Result<Option<AthleteValueRecord>, PortError> {
        Ok(self
            .rows
            .get(&destination)
            .and_then(|row| record_of(destination, row)))
    }

    fn save_athlete_value_record(
        &mut self,
        destination: SyncDestination,
        ftp_w: Watt,
        source: AthleteValueSource,
        at_ms: i64,
    ) -> Result<AthleteValueRecord, PortError> {
        if source == AthleteValueSource::Default {
            return Err(PortError::Store(
                "an athlete record names a source: \"default\" is the absence of a record, not a \
                 value to store (SYNC-15)"
                    .to_string(),
            ));
        }
        let row = self.rows.entry(destination).or_default();
        row.record = Some((ftp_w, source, at_ms));
        Ok(record_of(destination, row).expect("the record was just written"))
    }

    fn record_athlete_value_pushed(
        &mut self,
        destination: SyncDestination,
        ftp_w: Watt,
        at_ms: i64,
    ) -> Result<AthleteValueRecord, PortError> {
        let row = self.rows.entry(destination).or_default();
        let Some((_, source, _)) = row.record else {
            return Err(PortError::Store(format!(
                "{} has no athlete value record: a push only carries a locally confirmed FTP \
                 (BE-84, SYNC-15)",
                destination.word()
            )));
        };
        if source != AthleteValueSource::Local {
            return Err(PortError::Store(format!(
                "{}'s athlete record names the source {:?}: only a locally confirmed FTP is ever \
                 pushed (WKT-16, SYNC-15)",
                destination.word(),
                source.word()
            )));
        }
        row.pushed = Some((ftp_w, at_ms));
        Ok(record_of(destination, row).expect("the record exists"))
    }

    fn athlete_value_proposal(
        &self,
        destination: SyncDestination,
    ) -> Result<Option<AthleteValueProposal>, PortError> {
        Ok(self
            .rows
            .get(&destination)
            .and_then(|row| row.proposal.clone()))
    }

    fn save_athlete_value_proposal(
        &mut self,
        proposal: &AthleteValueProposal,
    ) -> Result<AthleteValueProposal, PortError> {
        if proposal.source != AthleteValueSource::Intervals {
            return Err(PortError::Store(format!(
                "a proposal's source is \"intervals\", not {:?} (SYNC-15)",
                proposal.source.word()
            )));
        }
        self.rows.entry(proposal.destination).or_default().proposal = Some(proposal.clone());
        Ok(proposal.clone())
    }

    fn mark_athlete_value_proposal_declined(
        &mut self,
        destination: SyncDestination,
    ) -> Result<AthleteValueProposal, PortError> {
        let row = self.rows.entry(destination).or_default();
        let Some(proposal) = row.proposal.as_mut() else {
            return Err(PortError::Store(format!(
                "{} has no athlete value proposal to decline",
                destination.word()
            )));
        };
        proposal.declined = true;
        Ok(row.proposal.clone().expect("the proposal exists"))
    }

    fn clear_athlete_value_proposal(
        &mut self,
        destination: SyncDestination,
    ) -> Result<(), PortError> {
        if let Some(row) = self.rows.get_mut(&destination) {
            row.proposal = None;
        }
        Ok(())
    }
}

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn proposal(
    destination: SyncDestination,
    value: u16,
    fetched_at_ms: i64,
    current_local: u16,
    remote_updated_at_ms: Option<i64>,
) -> AthleteValueProposal {
    AthleteValueProposal {
        destination,
        value: watts(value),
        source: AthleteValueSource::Intervals,
        fetched_at_ms,
        current_local: watts(current_local),
        remote_updated_at_ms,
        declined: false,
    }
}

/// The `SyncAthleteValuesPort` contract (SYNC-15, NFR-45, BE-84).
///
/// `fresh` returns a new store in its fresh-install state — for the adapter, a
/// new database file; for the testkit, an empty [`InMemoryAthleteValues`].
pub fn athlete_values_port_contract(mut fresh: impl FnMut() -> Box<dyn SyncAthleteValuesPort>) {
    let destination = SyncDestination::Intervals;

    // 1. A fresh store: every destination reads `off`, with no record and no
    //    proposal — never an invented on (SYNC-15, PLT-17).
    {
        let port = fresh();
        for each in SyncDestination::EVERY {
            assert_eq!(
                port.athlete_value_direction(each)
                    .expect("read the direction"),
                AthleteValueDirection::Off,
                "{} must read off at first run",
                each.word()
            );
            assert_eq!(
                port.athlete_value_record(each).expect("read the record"),
                None,
                "{} names no value it never confirmed or accepted",
                each.word()
            );
            assert_eq!(
                port.athlete_value_proposal(each)
                    .expect("read the proposal"),
                None,
                "{} has no proposal at first run",
                each.word()
            );
        }
    }

    // 2. The direction writes and reads back per destination, and the other
    //    destinations keep theirs.
    {
        let mut port = fresh();
        for direction in [
            AthleteValueDirection::Download,
            AthleteValueDirection::TwoWay,
            AthleteValueDirection::Off,
            AthleteValueDirection::Download,
        ] {
            let stored = port
                .set_athlete_value_direction(destination, direction)
                .expect("write the direction");
            assert_eq!(stored, direction);
            assert_eq!(
                port.athlete_value_direction(destination)
                    .expect("read back"),
                direction
            );
            assert_eq!(
                port.athlete_value_direction(SyncDestination::Strava)
                    .expect("the other destination reads"),
                AthleteValueDirection::Off,
                "a destination's direction never leaks into another's"
            );
        }
    }

    // 3. The athlete record names its source and time; a push is recorded only
    //    for a locally confirmed value.
    {
        let mut port = fresh();
        port.set_athlete_value_direction(destination, AthleteValueDirection::TwoWay)
            .expect("turn the direction on");
        let record = port
            .save_athlete_value_record(destination, watts(250), AthleteValueSource::Local, 1_000)
            .expect("confirm a local value");
        assert_eq!(record.destination, destination);
        assert_eq!(record.ftp_w, watts(250));
        assert_eq!(record.source, AthleteValueSource::Local);
        assert_eq!(record.at_ms, 1_000);
        assert_eq!(record.pushed_ftp_w, None);
        assert_eq!(record.pushed_at_ms, None);
        assert_eq!(
            port.athlete_value_direction(destination)
                .expect("read back"),
            AthleteValueDirection::TwoWay,
            "saving a record leaves the direction where it was"
        );

        let pushed = port
            .record_athlete_value_pushed(destination, watts(250), 1_500)
            .expect("record the push");
        assert_eq!(pushed.pushed_ftp_w, Some(watts(250)));
        assert_eq!(pushed.pushed_at_ms, Some(1_500));
        assert_eq!(pushed.source, AthleteValueSource::Local);

        // An accepted proposal is a record whose source is intervals; it is
        // never pushed.
        let accepted = port
            .save_athlete_value_record(
                destination,
                watts(265),
                AthleteValueSource::Intervals,
                2_000,
            )
            .expect("accept an intervals value");
        assert_eq!(accepted.source, AthleteValueSource::Intervals);
        assert_eq!(accepted.at_ms, 2_000);
        assert_eq!(
            accepted.pushed_ftp_w,
            Some(watts(250)),
            "an accepted value does not forget what was pushed before"
        );
        let refused = port
            .record_athlete_value_pushed(destination, watts(265), 2_500)
            .expect_err("an intervals-sourced value is never pushed");
        assert!(matches!(refused, PortError::Store(_)), "{refused:?}");
        assert!(
            port.athlete_value_record(destination)
                .expect("read the record")
                .expect("the record exists")
                .pushed_ftp_w
                == Some(watts(250)),
            "the refused push changed nothing"
        );
    }

    // 4. A refused record write and a refused push change nothing.
    {
        let mut port = fresh();
        let refused = port
            .save_athlete_value_record(destination, watts(250), AthleteValueSource::Default, 1_000)
            .expect_err("a record never names the 200 W default as its source");
        assert!(matches!(refused, PortError::Store(_)), "{refused:?}");
        assert_eq!(port.athlete_value_record(destination).expect("read"), None);
        let refused = port
            .record_athlete_value_pushed(destination, watts(250), 1_000)
            .expect_err("no record, nothing to push");
        assert!(matches!(refused, PortError::Store(_)), "{refused:?}");
    }

    // 5. The proposal: saved, read back, replaced, declined, cleared.
    {
        let mut port = fresh();
        let first = proposal(destination, 270, 10_000, 250, Some(9_000));
        let stored = port
            .save_athlete_value_proposal(&first)
            .expect("store a proposal");
        assert_eq!(stored, first);
        assert!(!stored.declined);
        assert_eq!(
            port.athlete_value_proposal(destination).expect("read"),
            Some(first.clone())
        );

        let second = proposal(destination, 275, 11_000, 250, Some(10_500));
        let stored = port
            .save_athlete_value_proposal(&second)
            .expect("replace the proposal");
        assert_eq!(stored, second, "the newer proposal replaces the older one");
        assert_eq!(
            port.athlete_value_proposal(destination).expect("read"),
            Some(second.clone())
        );

        let declined = port
            .mark_athlete_value_proposal_declined(destination)
            .expect("decline the proposal");
        assert!(declined.declined);
        assert_eq!(declined.value, second.value);
        assert_eq!(declined.fetched_at_ms, second.fetched_at_ms);
        let read = port
            .athlete_value_proposal(destination)
            .expect("read")
            .expect("the declined proposal stays stored");
        assert!(read.declined, "the decline is durable");

        port.clear_athlete_value_proposal(destination)
            .expect("clear the proposal");
        assert_eq!(
            port.athlete_value_proposal(destination).expect("read"),
            None
        );
        port.clear_athlete_value_proposal(destination)
            .expect("clearing an absent proposal is a no-op");

        let refused = port
            .mark_athlete_value_proposal_declined(destination)
            .expect_err("nothing to decline");
        assert!(matches!(refused, PortError::Store(_)), "{refused:?}");
    }

    // 6. A proposal's source is intervals only; a direction change deletes
    //    nothing (SYNC-15: turning the setting off keeps what was imported).
    {
        let mut port = fresh();
        let mut bad = proposal(destination, 270, 10_000, 250, None);
        bad.source = AthleteValueSource::Local;
        let refused = port
            .save_athlete_value_proposal(&bad)
            .expect_err("a proposal's source is intervals");
        assert!(matches!(refused, PortError::Store(_)), "{refused:?}");
        assert_eq!(
            port.athlete_value_proposal(destination).expect("read"),
            None
        );

        port.set_athlete_value_direction(destination, AthleteValueDirection::Download)
            .expect("turn the direction on");
        port.save_athlete_value_record(
            destination,
            watts(265),
            AthleteValueSource::Intervals,
            2_000,
        )
        .expect("accept a value");
        let good = proposal(destination, 280, 3_000, 265, None);
        port.save_athlete_value_proposal(&good)
            .expect("store a proposal");

        port.set_athlete_value_direction(destination, AthleteValueDirection::Off)
            .expect("turn the direction off");
        assert_eq!(
            port.athlete_value_direction(destination).expect("read"),
            AthleteValueDirection::Off
        );
        let record = port
            .athlete_value_record(destination)
            .expect("read")
            .expect("turning the direction off keeps what was imported");
        assert_eq!(record.ftp_w, watts(265));
        assert_eq!(record.source, AthleteValueSource::Intervals);
        assert_eq!(
            port.athlete_value_proposal(destination).expect("read"),
            Some(good),
            "turning the direction off deletes nothing"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_in_memory_double_satisfies_the_athlete_values_port_contract() {
        athlete_values_port_contract(|| Box::new(InMemoryAthleteValues::new()));
    }
}
