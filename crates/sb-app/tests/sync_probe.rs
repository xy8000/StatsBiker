//! Operator finding V17-3 (2026-12-25) — the credential probe use case over
//! the `sb-testkit` doubles: one lightweight read with the stored key, no
//! upload, 200 → accepted, 401/403 → rejected (the record turns `rejected`),
//! any other answer or a network failure → failed with the redacted reason.
//!
//! The doubles are the testkit's: `InMemorySecrets`, `InMemorySyncCredentials`
//! and `FakeCredentialProbe` — no network, no adapter, no wall clock.

use sb_app::{
    CredentialProbePorts, NO_CREDENTIAL_REASON, credential_state, credential_state_for,
    probe_credential, probe_credential_for, set_credential, set_credential_for,
};
use sb_ports::{
    CredentialProbeOutcome, CredentialProbeReport, PortError, Secret, SyncCredentialState,
    SyncCredentialsPort, SyncDestination,
};
use sb_testkit::{FakeCredentialProbe, InMemorySecrets, InMemorySyncCredentials};

const DUMMY_KEY: &str = "test-key-not-real";
const NOW_MS: i64 = 1_797_444_000_000;

#[test]
fn probing_one_destination_reads_and_marks_only_that_destination() {
    let mut secrets = InMemorySecrets::new();
    let mut records = InMemorySyncCredentials::new();
    let keys = [
        (SyncDestination::Intervals, "intervals-key-1111"),
        (SyncDestination::Strava, "strava-token-2222"),
        (SyncDestination::Garmin, "garmin-key-3333"),
    ];
    for (destination, key) in keys {
        set_credential_for(
            destination,
            &mut secrets,
            &mut records,
            &Secret::new(key),
            NOW_MS,
        )
        .expect("the key saves for its destination");
    }
    let probe = FakeCredentialProbe::new();
    for (destination, key) in keys {
        let view = probe_credential_for(
            destination,
            CredentialProbePorts {
                records: &mut records,
                secrets: &secrets,
                probe: &probe,
            },
        )
        .expect("the probe answers");
        assert_eq!(view.outcome, CredentialProbeOutcome::Accepted);
        assert_eq!(view.credential.state, SyncCredentialState::Saved);
        let request = probe.last_request().expect("the probe was recorded");
        assert_eq!(request.destination, destination);
        assert_eq!(request.api_key.expose(), key);
    }
    assert_eq!(probe.call_count(), 3);

    // A Strava 401 marks only Strava rejected: Intervals and Garmin stay saved.
    probe.push_report(CredentialProbeReport {
        outcome: CredentialProbeOutcome::AuthRejected,
        http_status: Some(401),
        error_text: Some("401 Unauthorized".to_string()),
    });
    let rejected = probe_credential_for(
        SyncDestination::Strava,
        CredentialProbePorts {
            records: &mut records,
            secrets: &secrets,
            probe: &probe,
        },
    )
    .expect("the refusal answers");
    assert_eq!(rejected.outcome, CredentialProbeOutcome::AuthRejected);
    assert_eq!(rejected.credential.state, SyncCredentialState::Rejected);
    assert_eq!(
        credential_state_for(SyncDestination::Strava, &records, &secrets)
            .expect("the credential reads")
            .state,
        SyncCredentialState::Rejected
    );
    for other in [SyncDestination::Intervals, SyncDestination::Garmin] {
        assert_eq!(
            credential_state_for(other, &records, &secrets)
                .expect("the credential reads")
                .state,
            SyncCredentialState::Saved,
            "a rejection of one destination leaves the others saved"
        );
    }

    // A destination with no saved credential sends nothing.
    let secrets = InMemorySecrets::new();
    let mut records = InMemorySyncCredentials::new();
    let probe = FakeCredentialProbe::new();
    let view = probe_credential_for(
        SyncDestination::Garmin,
        CredentialProbePorts {
            records: &mut records,
            secrets: &secrets,
            probe: &probe,
        },
    )
    .expect("the no-credential answer");
    assert_eq!(view.outcome, CredentialProbeOutcome::Failed);
    assert_eq!(view.error_text.as_deref(), Some(NO_CREDENTIAL_REASON));
    assert_eq!(probe.call_count(), 0);
}

fn saved() -> (InMemorySecrets, InMemorySyncCredentials) {
    let mut secrets = InMemorySecrets::new();
    let mut records = InMemorySyncCredentials::new();
    set_credential(&mut secrets, &mut records, &Secret::new(DUMMY_KEY), NOW_MS)
        .expect("the key saves in the in-memory keystore");
    (secrets, records)
}

#[test]
fn an_accepted_probe_leaves_the_credential_saved_and_sends_the_stored_key_once() {
    let (secrets, mut records) = saved();
    let probe = FakeCredentialProbe::new();
    // No scripted report: the double's default answer is `accepted`, HTTP 200.

    let view = probe_credential(CredentialProbePorts {
        records: &mut records,
        secrets: &secrets,
        probe: &probe,
    })
    .expect("the probe answers");

    assert_eq!(view.outcome, CredentialProbeOutcome::Accepted);
    assert_eq!(view.outcome_word(), "accepted");
    assert_eq!(view.http_status, Some(200));
    assert_eq!(view.error_text, None);
    assert_eq!(view.credential.state, SyncCredentialState::Saved);
    assert_eq!(probe.call_count(), 1);
    assert_eq!(probe.requests().len(), 1);
    let request = probe.last_request().expect("the probe was recorded");
    assert_eq!(request.destination, SyncDestination::Intervals);
    assert_eq!(request.api_key.expose(), DUMMY_KEY);
    let debug = format!("{request:?}");
    assert!(!debug.contains(DUMMY_KEY), "{debug}");
    // The probe path uploads nothing: the credential record and the keystore
    // stay as they were.
    assert_eq!(
        credential_state(&records, &secrets)
            .expect("the credential reads")
            .state,
        SyncCredentialState::Saved
    );
}

#[test]
fn a_401_or_403_marks_the_credential_rejected_and_keeps_the_last_four() {
    for status in [401u16, 403u16] {
        let (secrets, mut records) = saved();
        let probe = FakeCredentialProbe::new();
        probe.push_report(CredentialProbeReport {
            outcome: CredentialProbeOutcome::AuthRejected,
            http_status: Some(status),
            error_text: Some(format!(
                "{status} Unauthorized: Authorization: Basic QVBJX0tFWTp0ZXN0LWtleS1ub3QtcmVhbA=="
            )),
        });

        let view = probe_credential(CredentialProbePorts {
            records: &mut records,
            secrets: &secrets,
            probe: &probe,
        })
        .expect("the refusal answers");

        assert_eq!(view.outcome, CredentialProbeOutcome::AuthRejected);
        assert_eq!(view.outcome_word(), "rejected");
        assert_eq!(view.http_status, Some(status));
        assert_eq!(view.credential.state, SyncCredentialState::Rejected);
        assert_eq!(view.credential.last_four.as_deref(), Some("real"));
        let text = view.error_text.expect("the reason");
        assert!(text.starts_with(&format!("{status} ")), "{text}");
        assert!(!text.contains(DUMMY_KEY), "{text}");
        assert!(
            !text.contains("QVBJX0tFWTp0ZXN0LWtleS1ub3QtcmVhbA=="),
            "{text}"
        );
        assert!(text.contains("Basic ••••"), "{text}");
        // The rejected state is persisted: the next status read sees it.
        let record = records
            .credential_record(SyncDestination::Intervals)
            .expect("the record reads")
            .expect("a record is stored");
        assert_eq!(record.state, SyncCredentialState::Rejected);

        // A second probe of the same rejected record still asks the destination.
        probe.push_report(CredentialProbeReport {
            outcome: CredentialProbeOutcome::AuthRejected,
            http_status: Some(status),
            error_text: None,
        });
        let again = probe_credential(CredentialProbePorts {
            records: &mut records,
            secrets: &secrets,
            probe: &probe,
        })
        .expect("the second probe answers");
        assert_eq!(again.outcome, CredentialProbeOutcome::AuthRejected);
        assert_eq!(probe.call_count(), 2);
        assert_eq!(again.error_text, None);
    }
}

#[test]
fn a_network_failure_is_failed_with_its_redacted_reason_and_writes_nothing() {
    let (secrets, mut records) = saved();
    let before = records
        .credential_record(SyncDestination::Intervals)
        .expect("the record reads")
        .expect("a record is stored");
    let probe = FakeCredentialProbe::new();
    probe.push_report(CredentialProbeReport {
        outcome: CredentialProbeOutcome::Failed,
        http_status: None,
        error_text: Some(format!(
            "credential probe request failed: connection refused (API_KEY:{DUMMY_KEY})"
        )),
    });

    let view = probe_credential(CredentialProbePorts {
        records: &mut records,
        secrets: &secrets,
        probe: &probe,
    })
    .expect("a failed probe is an answer, not an error");

    assert_eq!(view.outcome, CredentialProbeOutcome::Failed);
    assert_eq!(view.outcome_word(), "failed");
    assert_eq!(view.http_status, None);
    let text = view.error_text.expect("the reason");
    assert!(text.contains("connection refused"), "{text}");
    assert!(!text.contains(DUMMY_KEY), "{text}");
    assert!(text.contains("API_KEY:••••"), "{text}");
    assert_eq!(view.credential.state, SyncCredentialState::Saved);
    // Nothing was written: the record is the one saved before the probe.
    assert_eq!(
        records
            .credential_record(SyncDestination::Intervals)
            .expect("the record reads"),
        Some(before)
    );
}

#[test]
fn a_port_error_from_the_probe_is_failed_with_its_reason() {
    let (secrets, mut records) = saved();
    let probe = FakeCredentialProbe::new();
    probe.push_error(PortError::Unavailable(
        "the Intervals.icu upload base URL is empty",
    ));

    let view = probe_credential(CredentialProbePorts {
        records: &mut records,
        secrets: &secrets,
        probe: &probe,
    })
    .expect("a port error answers failed");

    assert_eq!(view.outcome, CredentialProbeOutcome::Failed);
    assert_eq!(view.http_status, None);
    let text = view.error_text.expect("the reason");
    assert!(text.contains("base URL is empty"), "{text}");
    assert_eq!(view.credential.state, SyncCredentialState::Saved);
}

#[test]
fn without_a_saved_key_nothing_is_probed_and_the_answer_says_why() {
    let secrets = InMemorySecrets::new();
    let mut records = InMemorySyncCredentials::new();
    let probe = FakeCredentialProbe::new();

    let view = probe_credential(CredentialProbePorts {
        records: &mut records,
        secrets: &secrets,
        probe: &probe,
    })
    .expect("the no-credential answer");

    assert_eq!(view.outcome, CredentialProbeOutcome::Failed);
    assert_eq!(view.http_status, None);
    assert_eq!(view.error_text.as_deref(), Some(NO_CREDENTIAL_REASON));
    assert_eq!(view.credential.state, SyncCredentialState::None);
    assert_eq!(probe.call_count(), 0, "no request without a key");

    // A record without its keystore entry reads `none` too: nothing is sent.
    let mut records_without_key = InMemorySyncCredentials::new();
    records_without_key
        .save_credential_record(
            SyncDestination::Intervals,
            "statsbiker.sync.intervals",
            "7f2a",
            NOW_MS,
        )
        .expect("the record stores");
    let view = probe_credential(CredentialProbePorts {
        records: &mut records_without_key,
        secrets: &secrets,
        probe: &probe,
    })
    .expect("the missing-key answer");
    assert_eq!(view.outcome, CredentialProbeOutcome::Failed);
    assert_eq!(view.error_text.as_deref(), Some(NO_CREDENTIAL_REASON));
    assert_eq!(probe.call_count(), 0);
}
