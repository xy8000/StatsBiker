//! BE-84 (SYNC-15, NFR-45, order 49 of the v0.4 plan) — the athlete-value use
//! case over the testkit doubles: a remote value arrives as a proposal and the
//! stored FTP is unchanged until accepted, accepting writes through the
//! confirmed path, declining changes nothing, a local edit in `twoWay` pushes
//! only after confirmation, off makes zero requests, a conflict shows both
//! values and their timestamps, and 100 injected conflicts produce 0 silent
//! overwrites.
//!
//! The doubles are the testkit's: `InMemorySyncSwitches`, `InMemorySyncCredentials`,
//! `InMemoryAthleteValues`, `InMemorySettings`, `InMemorySecrets` and
//! `FakeAthleteValueClient` — no network, no adapter, no clock (R4, Q45 = a).

use sb_app::{
    AppError, ValueSyncOutcome, ValueSyncPorts, accept_athlete_value_proposal, athlete_value_state,
    decline_athlete_value_proposal, record_local_ftp_confirmation, set_athlete_value_direction,
    sync_athlete_values,
};
use sb_domain::{AthleteValueDirection, AthleteValueNewer, AthleteValueWinner, Watt};
use sb_ports::{
    AthleteValueConflict, AthleteValueSource, PortError, Secret, SecretPort, SettingsPort,
    SyncAthleteValuesPort, SyncCredentialState, SyncCredentialsPort, SyncDestination,
    SyncSwitchKind, SyncSwitchesPort,
};
use sb_testkit::{
    AthleteValueCall, FakeAthleteValueClient, InMemoryAthleteValues, InMemorySecrets,
    InMemorySettings, InMemorySyncCredentials, InMemorySyncSwitches,
};

const DUMMY_KEY: &str = "test-key-not-real";
const DESTINATION: SyncDestination = SyncDestination::Intervals;
const REFERENCE: &str = "statsbiker.sync.intervals";
const ZONES: [u32; 5] = [150, 200, 240, 280, 320];

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

/// One harness: every double a value run needs, wired the way the shell wires
/// the real store, keystore and client.
struct Harness {
    switches: InMemorySyncSwitches,
    credentials: InMemorySyncCredentials,
    values: InMemoryAthleteValues,
    settings: InMemorySettings,
    secrets: InMemorySecrets,
    client: FakeAthleteValueClient,
}

impl Harness {
    fn new() -> Self {
        Self {
            switches: InMemorySyncSwitches::new(),
            credentials: InMemorySyncCredentials::new(),
            values: InMemoryAthleteValues::new(),
            settings: InMemorySettings::new(),
            secrets: InMemorySecrets::new(),
            client: FakeAthleteValueClient::new(),
        }
    }

    /// A harness with the destination's `metadata` switch on and a saved key.
    fn enabled() -> Self {
        let mut harness = Self::new();
        harness
            .switches
            .set_sync_switch(DESTINATION, SyncSwitchKind::Metadata, true)
            .unwrap();
        harness
            .secrets
            .store(REFERENCE, &Secret::new(DUMMY_KEY))
            .unwrap();
        harness
            .credentials
            .save_credential_record(DESTINATION, REFERENCE, "real", 1_000)
            .unwrap();
        harness
    }

    fn run(&mut self, now_ms: i64) -> sb_app::ValueSyncReport {
        let mut ports = ValueSyncPorts {
            switches: &self.switches,
            records: &mut self.credentials,
            values: &mut self.values,
            settings: &self.settings,
            secrets: &self.secrets,
            client: &self.client,
        };
        sync_athlete_values(&mut ports, DESTINATION, now_ms).expect("the run answers a report")
    }

    fn state(&self) -> sb_app::AthleteValueState {
        athlete_value_state(&self.switches, &self.settings, &self.values, DESTINATION)
            .expect("the state reads")
    }

    /// A locally confirmed FTP through the confirmed path plus the athlete
    /// record the shell writes with it.
    fn confirm_local_ftp(&mut self, ftp_w: u16, at_ms: i64) {
        self.settings
            .save(&sb_ports::SettingsPatch {
                ftp_w: Some(watts(ftp_w)),
                ..sb_ports::SettingsPatch::default()
            })
            .unwrap();
        record_local_ftp_confirmation(&mut self.values, DESTINATION, watts(ftp_w), at_ms).unwrap();
    }

    fn accept(&mut self) -> sb_app::AcceptedAthleteValue {
        accept_athlete_value_proposal(&mut self.settings, &mut self.values, DESTINATION)
            .expect("the proposal is accepted")
    }

    fn decline(&mut self) -> sb_ports::AthleteValueProposal {
        decline_athlete_value_proposal(&mut self.values, DESTINATION)
            .expect("the proposal declines")
    }
}

#[test]
fn an_off_direction_makes_zero_requests() {
    let mut harness = Harness::enabled();
    harness.client.script_read(270, &ZONES, Some(4_000));

    let report = harness.run(10_000);

    assert_eq!(report.outcome, ValueSyncOutcome::Off);
    assert_eq!(report.outcome.word(), "off");
    assert!(harness.client.made_no_call(), "off makes zero requests");
    assert_eq!(harness.settings.load().unwrap().ftp_w, watts(200));
    assert_eq!(harness.state().proposal, None);
}

#[test]
fn the_metadata_switch_off_makes_zero_requests_even_with_a_direction() {
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::TwoWay)
        .unwrap();
    harness
        .switches
        .set_sync_switch(DESTINATION, SyncSwitchKind::Metadata, false)
        .unwrap();
    harness.client.script_read(270, &ZONES, Some(4_000));

    let report = harness.run(10_000);

    assert_eq!(report.outcome, ValueSyncOutcome::SwitchOff);
    assert!(!report.switch_on);
    assert!(harness.client.made_no_call());
}

#[test]
fn no_credential_and_a_rejected_credential_make_zero_requests() {
    // No credential record at all.
    let mut harness = Harness::new();
    harness
        .switches
        .set_sync_switch(DESTINATION, SyncSwitchKind::Metadata, true)
        .unwrap();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
        .unwrap();
    harness.client.script_read(270, &ZONES, Some(4_000));
    assert_eq!(harness.run(10_000).outcome, ValueSyncOutcome::NoCredential);
    assert!(harness.client.made_no_call());

    // A record without its key in the keystore.
    let mut harness = Harness::new();
    harness
        .switches
        .set_sync_switch(DESTINATION, SyncSwitchKind::Metadata, true)
        .unwrap();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
        .unwrap();
    harness
        .credentials
        .save_credential_record(DESTINATION, REFERENCE, "real", 1_000)
        .unwrap();
    assert_eq!(harness.run(10_000).outcome, ValueSyncOutcome::NoCredential);
    assert!(harness.client.made_no_call());

    // The record marked rejected by an earlier 401/403.
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
        .unwrap();
    harness.credentials.mark_rejected(DESTINATION).unwrap();
    assert_eq!(
        harness.run(10_000).outcome,
        ValueSyncOutcome::CredentialRejected
    );
    assert!(harness.client.made_no_call());
}

#[test]
fn a_remote_ftp_arrives_as_a_proposal_and_the_stored_ftp_is_unchanged_until_accepted() {
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
        .unwrap();
    harness.client.script_read(270, &ZONES, Some(4_000));

    let report = harness.run(10_000);

    assert_eq!(report.outcome, ValueSyncOutcome::Proposed);
    let proposal = report.proposal.clone().expect("a proposal is on the table");
    assert_eq!(proposal.value, watts(270));
    assert_eq!(proposal.source, AthleteValueSource::Intervals);
    assert_eq!(proposal.fetched_at_ms, 10_000);
    assert_eq!(proposal.current_local, watts(200));
    assert_eq!(proposal.remote_updated_at_ms, Some(4_000));
    assert!(!proposal.declined);
    assert_eq!(
        report.zone_boundaries, ZONES,
        "the exposed zone boundaries are reported with the read"
    );

    // The stored FTP is untouched: still the 200 W default, not a confirmed value.
    let stored = harness.settings.load().unwrap();
    assert_eq!(stored.ftp_w, watts(200));
    assert!(
        stored.ftp_is_default,
        "a proposal is never a confirmed write"
    );
    assert_eq!(
        harness.state().record,
        None,
        "no athlete record names a proposal"
    );

    // The conflict statement: both values, both timestamps, the local wins.
    let state = harness.state();
    assert_eq!(state.direction, AthleteValueDirection::Download);
    let conflict = state
        .conflict
        .expect("a differing remote value is a conflict");
    assert_eq!(conflict.local_ftp_w, watts(200));
    assert_eq!(conflict.remote_ftp_w, watts(270));
    assert_eq!(conflict.local_at_ms, None, "the default names no time");
    assert_eq!(conflict.remote_at_ms, Some(4_000));
    assert_eq!(conflict.newer, AthleteValueNewer::Unknown);
    assert_eq!(
        conflict.winner,
        AthleteValueWinner::Local,
        "the stored value would win until the athlete confirms"
    );
}

#[test]
fn a_second_run_of_the_same_remote_value_keeps_the_one_proposal_and_its_fetch_instant() {
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
        .unwrap();
    harness.client.script_read(270, &ZONES, Some(4_000));
    harness.client.script_read(270, &ZONES, Some(4_000));

    let first = harness.run(10_000);
    let second = harness.run(20_000);

    assert_eq!(second.outcome, ValueSyncOutcome::Proposed);
    assert_eq!(
        second.proposal, first.proposal,
        "the same proposal, its instant kept"
    );
    assert_eq!(harness.client.read_count(), 2);
    assert_eq!(harness.client.push_count(), 0);
}

#[test]
fn accepting_writes_through_the_confirmed_path_and_the_next_run_is_unchanged() {
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
        .unwrap();
    harness.client.script_read(270, &ZONES, Some(4_000));
    harness.run(10_000);

    let accepted = harness.accept();

    assert_eq!(accepted.proposal.value, watts(270));
    let stored = harness.settings.load().unwrap();
    assert_eq!(stored.ftp_w, watts(270), "the confirmed write landed");
    assert!(
        !stored.ftp_is_default,
        "a confirmed FTP is not the default any more"
    );
    assert_eq!(accepted.record.source, AthleteValueSource::Intervals);
    assert_eq!(
        accepted.record.at_ms, 10_000,
        "the athlete record names the proposal's fetch instant"
    );
    let state = harness.state();
    assert_eq!(state.proposal, None, "the proposal is closed");
    assert_eq!(state.conflict, None);
    assert_eq!(
        state.record.expect("the record names the value").source,
        AthleteValueSource::Intervals
    );

    // The destination still holds 270: nothing left to propose.
    harness.client.script_read(270, &ZONES, Some(4_000));
    let report = harness.run(30_000);
    assert_eq!(report.outcome, ValueSyncOutcome::Unchanged);
    assert!(report.proposal.is_none());
}

#[test]
fn declining_changes_nothing_and_the_same_remote_value_is_not_offered_again() {
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
        .unwrap();
    harness.client.script_read(270, &ZONES, Some(4_000));
    harness.run(10_000);

    let declined = harness.decline();

    assert!(declined.declined);
    let stored = harness.settings.load().unwrap();
    assert_eq!(
        stored.ftp_w,
        watts(200),
        "declining leaves the stored value untouched"
    );
    assert!(stored.ftp_is_default);
    assert_eq!(
        harness.state().proposal,
        None,
        "a declined proposal is not offered"
    );

    // The same remote value is not proposed again.
    harness.client.script_read(270, &ZONES, Some(4_000));
    let again = harness.run(20_000);
    assert_eq!(again.outcome, ValueSyncOutcome::DeclinedBefore);
    assert!(again.proposal.is_none());
    assert_eq!(
        again.declined_before.expect("the declined identity").value,
        watts(270)
    );
    assert_eq!(harness.settings.load().unwrap().ftp_w, watts(200));

    // The destination changes the value: that is a new proposal.
    harness.client.script_read(275, &ZONES, Some(5_000));
    let changed = harness.run(30_000);
    assert_eq!(changed.outcome, ValueSyncOutcome::Proposed);
    assert_eq!(changed.proposal.expect("a new proposal").value, watts(275));
    assert_eq!(harness.settings.load().unwrap().ftp_w, watts(200));
}

#[test]
fn a_local_edit_in_two_way_pushes_only_a_locally_confirmed_ftp() {
    // A confirmed local FTP at 5 000; the destination still holds the older
    // 240 from 4 000.
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::TwoWay)
        .unwrap();
    harness.confirm_local_ftp(250, 5_000);
    harness.client.script_read(240, &ZONES, Some(4_000));
    harness.client.script_pushed();

    let report = harness.run(10_000);

    assert_eq!(report.outcome, ValueSyncOutcome::Pushed);
    assert_eq!(
        harness.client.calls(),
        vec![
            AthleteValueCall::Read {
                destination: DESTINATION
            },
            AthleteValueCall::Push {
                destination: DESTINATION,
                ftp_w: watts(250),
            },
        ],
        "the confirmed value is pushed after the read"
    );
    let record = report.record.expect("the record after the push");
    assert_eq!(record.pushed_ftp_w, Some(watts(250)));
    assert_eq!(record.pushed_at_ms, Some(10_000));
    assert_eq!(report.zone_boundaries, ZONES);
    assert_eq!(harness.settings.load().unwrap().ftp_w, watts(250));

    // A second run with the destination still answering 240: this
    // confirmation was already pushed, no second request.
    harness.client.script_read(240, &ZONES, Some(4_000));
    let again = harness.run(20_000);
    assert_eq!(again.outcome, ValueSyncOutcome::AlreadyPushed);
    assert_eq!(harness.client.push_count(), 1);
}

#[test]
fn in_download_a_confirmed_local_value_is_never_pushed() {
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
        .unwrap();
    harness.confirm_local_ftp(250, 5_000);
    harness.client.script_read(240, &ZONES, Some(4_000));

    let report = harness.run(10_000);

    assert_eq!(report.outcome, ValueSyncOutcome::Proposed);
    assert_eq!(harness.client.push_count(), 0, "download never pushes");
    assert_eq!(harness.settings.load().unwrap().ftp_w, watts(250));
}

#[test]
fn in_two_way_a_remote_that_is_newer_arrives_as_a_proposal_and_nothing_is_pushed() {
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::TwoWay)
        .unwrap();
    harness.confirm_local_ftp(250, 5_000);
    harness.client.script_read(270, &ZONES, Some(6_000));

    let report = harness.run(10_000);

    assert_eq!(report.outcome, ValueSyncOutcome::Proposed);
    assert_eq!(report.proposal.expect("a proposal").value, watts(270));
    assert_eq!(
        harness.client.push_count(),
        0,
        "the older local never overwrites a newer remote value unasked"
    );
    assert_eq!(harness.settings.load().unwrap().ftp_w, watts(250));
    let conflict = harness.state().conflict.expect("the conflict statement");
    assert_eq!(conflict.newer, AthleteValueNewer::Remote);
    assert_eq!(conflict.local_at_ms, Some(5_000));
    assert_eq!(conflict.remote_at_ms, Some(6_000));
    assert_eq!(conflict.winner, AthleteValueWinner::Local);
}

#[test]
fn in_two_way_the_never_confirmed_default_is_not_pushed() {
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::TwoWay)
        .unwrap();
    harness.client.script_read(270, &ZONES, Some(1_000));

    let report = harness.run(10_000);

    assert_eq!(report.outcome, ValueSyncOutcome::Proposed);
    assert_eq!(
        harness.client.push_count(),
        0,
        "the 200 W default is never pushed"
    );
    assert_eq!(harness.settings.load().unwrap().ftp_w, watts(200));
}

#[test]
fn a_refused_read_marks_the_credential_rejected_and_changes_nothing_else() {
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
        .unwrap();
    harness.client.script_read_auth_rejected();

    let report = harness.run(10_000);

    assert_eq!(report.outcome, ValueSyncOutcome::AuthRejected);
    assert!(report.error_text.is_some());
    let record = harness
        .credentials
        .credential_record(DESTINATION)
        .unwrap()
        .expect("the credential record exists");
    assert_eq!(record.state, SyncCredentialState::Rejected);
    assert_eq!(harness.settings.load().unwrap().ftp_w, watts(200));
    assert_eq!(harness.state().proposal, None);
    assert_eq!(harness.client.push_count(), 0);
}

#[test]
fn a_failed_read_leaves_the_local_value_and_the_proposal_as_they_were() {
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
        .unwrap();
    harness.client.script_read(270, &ZONES, Some(4_000));
    harness.run(10_000);
    harness.client.script_read_failed();

    let report = harness.run(20_000);

    assert_eq!(report.outcome, ValueSyncOutcome::Failed);
    assert!(report.error_text.is_some());
    assert_eq!(harness.settings.load().unwrap().ftp_w, watts(200));
    assert_eq!(
        harness
            .state()
            .proposal
            .expect("the earlier proposal stays")
            .value,
        watts(270)
    );
}

#[test]
fn a_destination_without_an_ftp_proposes_nothing() {
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
        .unwrap();
    harness.client.script_read_no_value();

    let report = harness.run(10_000);

    assert_eq!(report.outcome, ValueSyncOutcome::NoRemoteValue);
    assert!(report.proposal.is_none());
    assert_eq!(report.remote_ftp_w, None);
    assert_eq!(harness.settings.load().unwrap().ftp_w, watts(200));
}

#[test]
fn a_remote_value_outside_the_confirmed_range_is_not_proposed() {
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
        .unwrap();
    harness.client.script_read(120, &ZONES, Some(4_000));

    let report = harness.run(10_000);

    assert_eq!(report.outcome, ValueSyncOutcome::OutOfRange);
    assert!(
        report.proposal.is_none(),
        "an unconfirmable value is not a proposal"
    );
    assert_eq!(
        report.remote_ftp_w,
        Some(watts(120)),
        "the read still reports what the destination holds"
    );
    assert_eq!(harness.settings.load().unwrap().ftp_w, watts(200));
}

#[test]
fn a_two_way_push_refused_only_marks_the_credential_on_a_401() {
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::TwoWay)
        .unwrap();
    harness.confirm_local_ftp(250, 5_000);
    harness.client.script_read(240, &ZONES, Some(4_000));
    harness.client.script_push_auth_rejected();

    let report = harness.run(10_000);

    assert_eq!(report.outcome, ValueSyncOutcome::AuthRejected);
    assert!(report.error_text.is_some());
    assert_eq!(
        harness
            .credentials
            .credential_record(DESTINATION)
            .unwrap()
            .unwrap()
            .state,
        SyncCredentialState::Rejected
    );
    let record = harness
        .values
        .athlete_value_record(DESTINATION)
        .unwrap()
        .unwrap();
    assert_eq!(
        record.pushed_ftp_w, None,
        "a refused push is not recorded as pushed"
    );

    // A plain failure keeps the credential saved and is not recorded as pushed.
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::TwoWay)
        .unwrap();
    harness.confirm_local_ftp(250, 5_000);
    harness.client.script_read(240, &ZONES, Some(4_000));
    harness.client.script_push_failed();
    let report = harness.run(10_000);
    assert_eq!(report.outcome, ValueSyncOutcome::PushFailed);
    assert_eq!(
        harness
            .credentials
            .credential_record(DESTINATION)
            .unwrap()
            .unwrap()
            .state,
        SyncCredentialState::Saved
    );
    assert_eq!(
        harness
            .values
            .athlete_value_record(DESTINATION)
            .unwrap()
            .unwrap()
            .pushed_ftp_w,
        None
    );
}

#[test]
fn the_state_view_names_the_direction_the_record_and_the_conflict() {
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::TwoWay)
        .unwrap();
    harness.confirm_local_ftp(250, 5_000);
    harness.client.script_read(270, &ZONES, Some(6_000));
    harness.run(10_000);

    let state = harness.state();

    assert_eq!(state.destination, DESTINATION);
    assert_eq!(state.direction, AthleteValueDirection::TwoWay);
    assert!(state.switch_on);
    assert_eq!(state.local_ftp_w, watts(250));
    let record = state.record.expect("the athlete record");
    assert_eq!(record.source, AthleteValueSource::Local);
    assert_eq!(record.at_ms, 5_000);
    let conflict: AthleteValueConflict = state.conflict.expect("the conflict statement");
    assert_eq!(conflict.local_ftp_w, watts(250));
    assert_eq!(conflict.remote_ftp_w, watts(270));
    assert_eq!(conflict.local_source, AthleteValueSource::Local);
    assert_eq!(conflict.newer, AthleteValueNewer::Remote);
    assert_eq!(conflict.winner, AthleteValueWinner::Local);
}

#[test]
fn a_hundred_injected_conflicts_produce_zero_silent_overwrites() {
    // NFR-45: 100 injected conflicts — remote newer, remote older, equal
    // timestamps and a remote value with no timestamp. A run never writes the
    // stored FTP: the value is the athlete's until a confirmation.
    let mut overwrites = 0;
    let mut proposals = 0;
    let mut pushes = 0;
    for index in 0..100_i64 {
        let mut harness = Harness::enabled();
        harness
            .values
            .set_athlete_value_direction(DESTINATION, AthleteValueDirection::TwoWay)
            .unwrap();
        let local_at = 10_000 + index * 1_000;
        let local_ftp = 200 + (index % 20) as u16;
        let remote_ftp = 200 + ((index + 7) % 20) as u16;
        harness.confirm_local_ftp(local_ftp, local_at);
        let remote_at = match index % 4 {
            0 => Some(local_at + 500), // remote newer
            1 => Some(local_at - 500), // remote older
            2 => Some(local_at),       // equal timestamps
            _ => None,                 // no remote timestamp
        };
        harness.client.script_read(remote_ftp, &ZONES, remote_at);
        harness.client.script_pushed();

        let report = harness.run(local_at + 2_000);

        let stored = harness.settings.load().unwrap();
        if stored.ftp_w != watts(local_ftp) {
            overwrites += 1;
        }
        assert!(
            !stored.ftp_is_default,
            "conflict {index}: the local confirmation stays a confirmation"
        );
        match report.outcome {
            ValueSyncOutcome::Proposed => proposals += 1,
            ValueSyncOutcome::Pushed => {
                pushes += 1;
                assert_eq!(
                    remote_at,
                    Some(local_at - 500),
                    "conflict {index}: only a strictly newer local is pushed"
                );
            }
            other => panic!("conflict {index}: unexpected outcome {other:?}"),
        }
    }
    assert_eq!(
        overwrites, 0,
        "NFR-45: 0 silent overwrites in 100 injected conflicts"
    );
    assert!(proposals > 0, "the script injected {proposals} proposals");
    assert!(pushes > 0, "the script injected {pushes} local-wins pushes");
    assert_eq!(proposals + pushes, 100, "every conflict was decided");
}

#[test]
fn the_run_refuses_a_destination_other_than_intervals() {
    let mut harness = Harness::new();
    let mut ports = ValueSyncPorts {
        switches: &harness.switches,
        records: &mut harness.credentials,
        values: &mut harness.values,
        settings: &harness.settings,
        secrets: &harness.secrets,
        client: &harness.client,
    };
    let error = sync_athlete_values(&mut ports, SyncDestination::Strava, 10_000)
        .expect_err("athlete values are Intervals.icu's alone (SYNC-15)");
    assert!(
        matches!(error, AppError::Port(PortError::Store(_))),
        "{error:?}"
    );
    assert!(harness.client.made_no_call());
}

#[test]
fn turning_the_direction_off_stops_both_directions_and_keeps_what_was_imported() {
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
        .unwrap();
    harness.client.script_read(270, &ZONES, Some(4_000));
    harness.run(10_000);
    harness.accept();
    harness.client.script_read(280, &ZONES, Some(5_000));
    harness.run(20_000);

    set_athlete_value_direction(&mut harness.values, DESTINATION, AthleteValueDirection::Off)
        .unwrap();
    let report = harness.run(30_000);

    assert_eq!(report.outcome, ValueSyncOutcome::Off);
    assert_eq!(harness.settings.load().unwrap().ftp_w, watts(270));
    let state = harness.state();
    assert_eq!(state.direction, AthleteValueDirection::Off);
    assert_eq!(
        state
            .record
            .expect("the imported value stays recorded")
            .ftp_w,
        watts(270)
    );
    assert_eq!(
        state.proposal.expect("the proposal stays stored").value,
        watts(280),
        "turning the direction off deletes nothing"
    );
    assert_eq!(
        harness.client.read_count(),
        2,
        "no request after the direction went off"
    );
}

/// A three-block plan at the 200 W default FTP: 50 % (100 W), 100 % (200 W),
/// 75 % (150 W). Re-based on 270 W they resolve to 135, 270 and 202 W.
fn three_block_template() -> sb_domain::WorkoutTemplate {
    use sb_domain::{
        Segment, SegmentKind, Target, TargetSpec, TemplatePart, WorkoutId, WorkoutTemplate,
    };
    let segment = |label: &str, percent: u16| Segment {
        kind: SegmentKind::Work,
        label: label.to_owned(),
        duration_s: 10,
        target: TargetSpec::Power(Target::PercentFtp(percent)),
        cadence_rpm: None,
    };
    WorkoutTemplate::new(
        WorkoutId::new("test-athlete-value-boundary").unwrap(),
        "Athlete value boundary test",
        "Blocks for the BE-84 next-boundary acceptance test.",
        false,
        None,
        vec![
            TemplatePart::Segment(segment("Warm-up", 50)),
            TemplatePart::Segment(segment("Work", 100)),
            TemplatePart::Segment(segment("Cool-down", 75)),
        ],
    )
    .unwrap()
}

#[test]
fn an_accepted_proposal_reaches_the_next_segment_boundary_through_the_confirmed_path() {
    use sb_app::{SessionHost, SessionPorts, SessionSettings, SessionState, WorkoutLibrary};
    use sb_ports::Capabilities;
    use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

    let mut trainer = FakeTrainer::new(Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Default::default()
    });
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);

    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
        .unwrap();
    harness.client.script_read(270, &ZONES, Some(4_000));

    let mut host = SessionHost::new(
        WorkoutLibrary::new([three_block_template()]).unwrap(),
        SessionSettings::default(),
    );
    host.choose("test-athlete-value-boundary").unwrap();
    {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        host.go(&mut ports).unwrap();
    }
    assert_eq!(trainer.writes, vec![watts(100)], "GO writes block 0 once");

    // Half-way through block 0 the remote FTP arrives as a proposal: the
    // running ride and the stored FTP are untouched.
    clock.advance_ms(5_000);
    harness.run(10_000);
    assert_eq!(harness.settings.load().unwrap().ftp_w, watts(200));
    {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        let snapshot = host.snapshot(&mut ports);
        assert_eq!(snapshot.state, SessionState::Running);
        assert_eq!(snapshot.target_w, Some(watts(100)));
    }

    // Accepting is an ordinary confirmed FTP write: the store holds 270 W, and
    // the session half is told the same value (the shell's accept calls
    // `SessionHost::set_ftp` with it). The running block is re-priced at once
    // (operator rule 2026-12-27): 50 % of 270 W = 135 W.
    let accepted = harness.accept();
    assert_eq!(accepted.settings.ftp_w, watts(270));
    let edited = {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        host.set_ftp(&mut ports, accepted.record.ftp_w).unwrap()
    };
    assert_eq!(edited.block_index, Some(0), "still the running block");
    assert_eq!(
        edited.target_w,
        Some(watts(135)),
        "50 % of 270 W — the running block is re-priced at once"
    );
    assert_eq!(
        edited.ftp,
        watts(270),
        "the accepted base is in force at once"
    );

    // The boundary at 10 s resolves block 1 (100 % FTP) on the accepted 270 W.
    clock.advance_ms(5_000);
    {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        host.tick(&mut ports).unwrap();
        let boundary = host.snapshot(&mut ports);
        assert_eq!(boundary.block_index, Some(1));
        assert_eq!(boundary.target_w, Some(watts(270)));
        assert_eq!(boundary.ftp, watts(270), "the accepted value is in force");
    }
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(135), watts(270)],
        "one write for the repriced running target and one for the boundary"
    );
}

#[test]
fn an_unavailable_keystore_is_no_credential_and_makes_zero_requests() {
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
        .unwrap();
    harness.secrets = InMemorySecrets::unavailable();
    harness.client.script_read(270, &ZONES, Some(4_000));

    let report = harness.run(10_000);

    assert_eq!(report.outcome, ValueSyncOutcome::NoCredential);
    assert!(
        !report.outcome.made_a_request(),
        "the keystore is no request"
    );
    assert!(harness.client.made_no_call());
    assert_eq!(harness.settings.load().unwrap().ftp_w, watts(200));
    assert_eq!(harness.state().proposal, None);
}

#[test]
fn a_stale_proposal_is_cleared_when_the_destination_and_the_store_agree() {
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
        .unwrap();
    harness.client.script_read(270, &ZONES, Some(4_000));
    let first = harness.run(10_000);
    assert_eq!(first.outcome, ValueSyncOutcome::Proposed);
    assert!(first.has_proposal());

    // The athlete confirms the same value locally (not through the proposal):
    // the destination now agrees and the waiting proposal is no conflict.
    harness.confirm_local_ftp(270, 12_000);
    harness.client.script_read(270, &ZONES, Some(4_000));
    let second = harness.run(14_000);

    assert_eq!(second.outcome, ValueSyncOutcome::Unchanged);
    assert!(!second.has_proposal());
    assert_eq!(
        second.record.expect("the local record").source,
        AthleteValueSource::Local
    );
    let state = harness.state();
    assert_eq!(state.proposal, None, "the stale proposal is cleared");
    assert_eq!(state.conflict, None);
}

#[test]
fn a_changed_local_value_replaces_the_waiting_proposal_with_a_new_fetch_instant() {
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
        .unwrap();
    harness.client.script_read(270, &ZONES, Some(4_000));
    let first = harness.run(10_000);
    let waiting = first.proposal.expect("the proposal is on the table");
    assert_eq!(waiting.current_local, watts(200));
    assert_eq!(waiting.fetched_at_ms, 10_000);

    // A confirmed local edit moves the value the remote is compared against:
    // the same remote value is now a conflict against a different local one,
    // so a fresh proposal names the new local value and the new fetch instant.
    harness.confirm_local_ftp(210, 12_000);
    harness.client.script_read(270, &ZONES, Some(4_000));
    let second = harness.run(20_000);

    assert_eq!(second.outcome, ValueSyncOutcome::Proposed);
    let renewed = second.proposal.expect("a fresh proposal");
    assert_eq!(renewed.value, watts(270));
    assert_eq!(renewed.current_local, watts(210));
    assert_eq!(renewed.fetched_at_ms, 20_000);
    assert_eq!(renewed.remote_updated_at_ms, Some(4_000));
    let conflict = harness.state().conflict.expect("both values named");
    assert_eq!(conflict.local_ftp_w, watts(210));
    assert_eq!(conflict.remote_ftp_w, watts(270));
    assert_eq!(conflict.winner, AthleteValueWinner::Local);
}

#[test]
fn accepting_or_declining_without_a_proposal_is_a_loud_store_error() {
    let mut harness = Harness::enabled();

    let accepted =
        accept_athlete_value_proposal(&mut harness.settings, &mut harness.values, DESTINATION)
            .expect_err("there is no proposal to accept");
    assert!(
        matches!(accepted, AppError::Port(PortError::Store(_))),
        "{accepted:?}"
    );
    let declined = decline_athlete_value_proposal(&mut harness.values, DESTINATION)
        .expect_err("there is no proposal to decline");
    assert!(
        matches!(declined, AppError::Port(PortError::Store(_))),
        "{declined:?}"
    );

    assert_eq!(harness.settings.load().unwrap().ftp_w, watts(200));
    let state = harness.state();
    assert_eq!(state.record, None);
    assert_eq!(state.proposal, None);
}

#[test]
fn a_declined_proposal_is_hidden_from_the_state_and_an_out_of_range_one_cannot_be_applied() {
    let mut harness = Harness::enabled();
    harness
        .values
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
        .unwrap();
    harness.client.script_read(270, &ZONES, Some(4_000));
    assert_eq!(harness.run(10_000).outcome, ValueSyncOutcome::Proposed);
    harness.decline();

    let state = harness.state();
    assert_eq!(
        state.proposal, None,
        "a declined proposal is never offered again"
    );
    assert_eq!(state.conflict, None);
    assert_eq!(state.local_ftp_w, watts(200));

    // The store refuses a value outside the WKT-16 range at the confirmed
    // write even if a proposal carrying it reached the table: nothing changes.
    let mut harness = Harness::enabled();
    harness
        .values
        .save_athlete_value_proposal(&sb_ports::AthleteValueProposal {
            destination: DESTINATION,
            value: watts(120),
            source: AthleteValueSource::Intervals,
            fetched_at_ms: 8_000,
            current_local: watts(200),
            remote_updated_at_ms: Some(4_000),
            declined: false,
        })
        .unwrap();
    let refused =
        accept_athlete_value_proposal(&mut harness.settings, &mut harness.values, DESTINATION)
            .expect_err("120 W is not a confirmable FTP");
    assert!(matches!(refused, AppError::Domain(_)), "{refused:?}");
    assert_eq!(harness.settings.load().unwrap().ftp_w, watts(200));
    assert_eq!(harness.state().record, None);
    assert!(
        harness.state().proposal.is_some(),
        "the refused accept changed nothing"
    );
}
