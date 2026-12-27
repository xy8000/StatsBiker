//! Operator finding V17-3 (2026-12-25) — the credential probe over the local
//! fake server: one authenticated `GET /api/v1/athlete/0` with the stored key,
//! no ride uploaded and nothing written.
//!
//! Every test points [`IntervalsUpload`] at a `sb_testkit::FakeIntervalsServer`
//! bound to `127.0.0.1:0`; no test opens a non-loopback socket. No assertion
//! message prints the dummy key or the `Authorization` header.

use std::time::{Duration, Instant};

use sb_adapter_sync::garmin::TOKEN_PATH;
use sb_adapter_sync::{GarminConnect, IntervalsUpload, StravaUpload};
use sb_ports::{
    CredentialProbeOutcome, CredentialProbePort, CredentialProbeRequest, PortError, Secret,
    SyncDestination,
};
use sb_testkit::{FakeAnswer, FakeIntervalsServer};

/// The obvious dummy of §2.3 item 12 — never a real key.
const DUMMY_KEY: &str = "test-key-not-real";
/// `base64("API_KEY:test-key-not-real")` — the credential form a test plants
/// in a response body to prove the redaction.
const DUMMY_KEY_BASE64: &str = "QVBJX0tFWTp0ZXN0LWtleS1ub3QtcmVhbA==";

fn probe_request() -> CredentialProbeRequest {
    CredentialProbeRequest {
        destination: SyncDestination::Intervals,
        api_key: Secret::new(DUMMY_KEY),
    }
}

fn prober(server: &FakeIntervalsServer) -> IntervalsUpload {
    IntervalsUpload::new(server.base_url())
}

#[test]
fn a_200_answer_is_accepted_and_reads_the_athlete_endpoint_with_the_stored_key() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(200, r#"{"id":"i55751783"}"#));

    let report = prober(&server)
        .probe_credential(&probe_request())
        .expect("an HTTP answer is a probe report, not a port error");

    assert_eq!(report.outcome, CredentialProbeOutcome::Accepted);
    assert_eq!(report.outcome.word(), "accepted");
    assert_eq!(report.http_status, Some(200));
    assert_eq!(report.error_text, None);

    assert_eq!(server.request_count(), 1);
    assert_eq!(server.answers_remaining(), 0);
    let request = server.last_request().expect("the probe was captured");
    assert_eq!(request.method, "GET");
    assert_eq!(request.path, "/api/v1/athlete/0");
    assert!(
        request.parts().is_empty(),
        "no multipart body: nothing is uploaded"
    );
    request.assert_basic_auth(DUMMY_KEY);
}

#[test]
fn a_401_and_a_403_answer_are_auth_rejected_with_the_redacted_status_line() {
    for status in [401u16, 403u16] {
        let server = FakeIntervalsServer::start();
        server.script(FakeAnswer::new(
            status,
            format!(
                r#"{{"error":"bad key","echo":"Authorization: Basic {DUMMY_KEY_BASE64}","pair":"API_KEY:{DUMMY_KEY}"}}"#
            ),
        ));

        let report = prober(&server)
            .probe_credential(&probe_request())
            .expect("a refusal is a probe report");

        assert_eq!(report.outcome, CredentialProbeOutcome::AuthRejected);
        assert_eq!(report.outcome.word(), "rejected");
        assert_eq!(report.http_status, Some(status));
        let text = report.error_text.expect("the refusal reason");
        assert!(text.starts_with(&format!("{status} ")), "{text}");
        assert!(text.contains("bad key"), "{text}");
        assert!(!text.contains(DUMMY_KEY), "{text}");
        assert!(!text.contains(DUMMY_KEY_BASE64), "{text}");
        assert!(!text.contains("Basic "), "{text}");
    }
}

#[test]
fn another_status_is_failed_and_never_echoes_the_key() {
    for status in [404u16, 429u16, 500u16] {
        let server = FakeIntervalsServer::start();
        server.script(FakeAnswer::new(
            status,
            format!(r#"{{"error":"nope","key":"{DUMMY_KEY}"}}"#),
        ));

        let report = prober(&server)
            .probe_credential(&probe_request())
            .expect("any status is a probe report");

        assert_eq!(report.outcome, CredentialProbeOutcome::Failed);
        assert_eq!(report.outcome.word(), "failed");
        assert_eq!(report.http_status, Some(status));
        let text = report.error_text.expect("the failure reason");
        assert!(text.starts_with(&format!("{status} ")), "{text}");
        assert!(!text.contains(DUMMY_KEY), "{text}");
    }
}

#[test]
fn a_refused_connection_is_failed_with_no_http_status() {
    let mut server = FakeIntervalsServer::start();
    let base_url = server.base_url();
    server.refuse_connections();

    let report = IntervalsUpload::new(base_url)
        .probe_credential(&probe_request())
        .expect("a refused connection is a probe report");

    assert_eq!(report.outcome, CredentialProbeOutcome::Failed);
    assert_eq!(report.http_status, None);
    let text = report.error_text.expect("the transport reason");
    assert!(!text.is_empty(), "the reason is readable");
    assert!(!text.contains(DUMMY_KEY), "{text}");
    assert_eq!(server.request_count(), 0);
}

#[test]
fn a_timeout_without_an_answer_is_failed_and_stays_under_two_seconds() {
    let server = FakeIntervalsServer::start();
    server.script_timeout();
    let client = IntervalsUpload::new(server.base_url()).with_timeout(Duration::from_millis(250));

    let started = Instant::now();
    let report = client
        .probe_credential(&probe_request())
        .expect("a timeout report");
    let elapsed = started.elapsed();

    assert_eq!(report.outcome, CredentialProbeOutcome::Failed);
    assert_eq!(report.http_status, None);
    let text = report.error_text.expect("the timeout reason");
    assert!(
        text.to_ascii_lowercase().contains("timeout")
            || text.to_ascii_lowercase().contains("timed out"),
        "{text}"
    );
    assert!(!text.contains(DUMMY_KEY), "{text}");
    assert!(
        elapsed < Duration::from_secs(2),
        "the configured timeout keeps the scenario under 2 s: {elapsed:?}"
    );
    assert_eq!(
        server.request_count(),
        1,
        "the hanging request was captured"
    );
    server.stop();
}

#[test]
fn an_empty_base_url_is_unavailable_before_any_request() {
    let client = IntervalsUpload::new("   ");
    let error = client
        .probe_credential(&probe_request())
        .expect_err("no request can be attempted without a base URL");
    assert!(matches!(error, PortError::Unavailable(_)), "{error}");
}

#[test]
fn the_strava_probe_reads_the_athlete_endpoint_with_the_bearer_token_and_accepts_200() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(200, r#"{"id":123456,"firstname":"Test"}"#));
    let request = CredentialProbeRequest {
        destination: SyncDestination::Strava,
        api_key: Secret::new(DUMMY_KEY),
    };
    let report = StravaUpload::new(server.base_url())
        .probe_credential(&request)
        .expect("an HTTP answer is a probe report");
    assert_eq!(report.outcome, CredentialProbeOutcome::Accepted);
    assert_eq!(report.http_status, Some(200));
    assert_eq!(report.error_text, None);
    assert_eq!(server.request_count(), 1);
    let captured = server.last_request().expect("the probe was captured");
    assert_eq!(captured.method, "GET");
    assert_eq!(captured.path, "/api/v3/athlete");
    assert!(captured.parts().is_empty(), "no upload is sent");
    captured.assert_bearer_auth(DUMMY_KEY);
}

#[test]
fn the_strava_probe_marks_401_and_403_auth_rejected_with_redacted_text() {
    for status in [401u16, 403u16] {
        let server = FakeIntervalsServer::start();
        server.script(FakeAnswer::new(
            status,
            format!(r#"{{"message":"bad token","echo":"Authorization: Bearer {DUMMY_KEY}"}}"#),
        ));
        let request = CredentialProbeRequest {
            destination: SyncDestination::Strava,
            api_key: Secret::new(DUMMY_KEY),
        };
        let report = StravaUpload::new(server.base_url())
            .probe_credential(&request)
            .expect("a refusal is a probe report");
        assert_eq!(report.outcome, CredentialProbeOutcome::AuthRejected);
        assert_eq!(report.http_status, Some(status));
        let text = report.error_text.expect("the refusal reason");
        assert!(text.starts_with(&format!("{status} ")), "{text}");
        assert!(text.contains("bad token"), "{text}");
        assert!(!text.contains(DUMMY_KEY), "{text}");
        assert!(!text.contains("Bearer "), "{text}");
    }
}

#[test]
fn the_garmin_probe_exchanges_the_personal_api_key_once_and_accepts_a_token() {
    let server = FakeIntervalsServer::start();
    server.script_garmin_token();
    let request = CredentialProbeRequest {
        destination: SyncDestination::Garmin,
        api_key: Secret::new(DUMMY_KEY),
    };
    let report = GarminConnect::new(server.base_url())
        .with_timeout(Duration::from_millis(400))
        .probe_credential(&request)
        .expect("an HTTP answer is a probe report");
    assert_eq!(report.outcome, CredentialProbeOutcome::Accepted);
    assert_eq!(report.http_status, Some(200));
    assert_eq!(report.error_text, None);
    assert_eq!(
        server.request_count(),
        1,
        "only the token exchange is sent; no activity listing"
    );
    let captured = server.last_request().expect("the probe was captured");
    assert_eq!(captured.method, "POST");
    assert_eq!(captured.path, TOKEN_PATH);
    let expected = format!("ApiKey {DUMMY_KEY}");
    assert!(
        captured
            .header("authorization")
            .is_some_and(|value| value == expected),
        "the token exchange sends the Personal API key header"
    );
}

#[test]
fn the_garmin_probe_marks_a_refused_key_auth_rejected_without_leaking_it() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(
        401,
        format!(r#"{{"message":"bad key","echo":"ApiKey {DUMMY_KEY}"}}"#),
    ));
    let request = CredentialProbeRequest {
        destination: SyncDestination::Garmin,
        api_key: Secret::new(DUMMY_KEY),
    };
    let report = GarminConnect::new(server.base_url())
        .with_timeout(Duration::from_millis(400))
        .probe_credential(&request)
        .expect("a refusal is a probe report");
    assert_eq!(report.outcome, CredentialProbeOutcome::AuthRejected);
    assert_eq!(report.http_status, Some(401));
    let text = report.error_text.expect("the refusal reason");
    assert!(text.starts_with("401 "), "{text}");
    assert!(text.contains("bad key"), "{text}");
    assert!(!text.contains(DUMMY_KEY), "{text}");
    assert!(!text.contains("ApiKey "), "{text}");
}

#[test]
fn the_strava_and_garmin_probes_refuse_a_wrong_destination_and_an_empty_base_url() {
    let strava = StravaUpload::new("http://127.0.0.1:9");
    let error = strava
        .probe_credential(&probe_request())
        .expect_err("the Strava client probes strava only");
    assert!(matches!(error, PortError::Unavailable(_)), "{error}");
    let garmin = GarminConnect::new("http://127.0.0.1:9");
    let strava_request = CredentialProbeRequest {
        destination: SyncDestination::Strava,
        api_key: Secret::new(DUMMY_KEY),
    };
    let error = garmin
        .probe_credential(&strava_request)
        .expect_err("the Garmin client probes garmin only");
    assert!(matches!(error, PortError::Unavailable(_)), "{error}");

    let strava_empty = StravaUpload::new("   ");
    let strava_request = CredentialProbeRequest {
        destination: SyncDestination::Strava,
        api_key: Secret::new(DUMMY_KEY),
    };
    let error = strava_empty
        .probe_credential(&strava_request)
        .expect_err("no Strava request without a base URL");
    assert!(matches!(error, PortError::Unavailable(_)), "{error}");
    let garmin_empty = GarminConnect::new("");
    let garmin_request = CredentialProbeRequest {
        destination: SyncDestination::Garmin,
        api_key: Secret::new(DUMMY_KEY),
    };
    let error = garmin_empty
        .probe_credential(&garmin_request)
        .expect_err("no Garmin request without a base URL");
    assert!(matches!(error, PortError::Unavailable(_)), "{error}");
}

#[test]
fn the_strava_probe_fails_on_other_statuses_a_transport_error_and_leaks_no_token() {
    for status in [429u16, 500u16] {
        let server = FakeIntervalsServer::start();
        server.script(FakeAnswer::new(
            status,
            format!(r#"{{"message":"nope","echo":"Authorization: Bearer {DUMMY_KEY}"}}"#),
        ));
        let request = CredentialProbeRequest {
            destination: SyncDestination::Strava,
            api_key: Secret::new(DUMMY_KEY),
        };
        let report = StravaUpload::new(server.base_url())
            .probe_credential(&request)
            .expect("any status is a probe report");
        assert_eq!(report.outcome, CredentialProbeOutcome::Failed);
        assert_eq!(report.http_status, Some(status));
        let text = report.error_text.expect("the failure reason");
        assert!(text.starts_with(&format!("{status} ")), "{text}");
        assert!(!text.contains(DUMMY_KEY), "{text}");
        assert!(!text.contains("Bearer "), "{text}");
    }

    let mut server = FakeIntervalsServer::start();
    let base_url = server.base_url();
    server.refuse_connections();
    let request = CredentialProbeRequest {
        destination: SyncDestination::Strava,
        api_key: Secret::new(DUMMY_KEY),
    };
    let report = StravaUpload::new(base_url)
        .probe_credential(&request)
        .expect("a refused connection is a probe report");
    assert_eq!(report.outcome, CredentialProbeOutcome::Failed);
    assert_eq!(report.http_status, None);
    let text = report.error_text.expect("the transport reason");
    assert!(!text.is_empty(), "the reason is readable");
    assert!(!text.contains(DUMMY_KEY), "{text}");
    assert_eq!(server.request_count(), 0);
}

#[test]
fn the_garmin_probe_fails_on_a_rate_limit_or_server_error_without_leaking_the_key() {
    for status in [429u16, 500u16] {
        let server = FakeIntervalsServer::start();
        server.script(FakeAnswer::new(
            status,
            format!(r#"{{"message":"nope","echo":"ApiKey {DUMMY_KEY}"}}"#),
        ));
        let request = CredentialProbeRequest {
            destination: SyncDestination::Garmin,
            api_key: Secret::new(DUMMY_KEY),
        };
        let report = GarminConnect::new(server.base_url())
            .with_timeout(Duration::from_millis(400))
            .probe_credential(&request)
            .expect("any status is a probe report");
        assert_eq!(report.outcome, CredentialProbeOutcome::Failed);
        assert_eq!(report.http_status, Some(status));
        let text = report.error_text.expect("the failure reason");
        assert!(text.starts_with(&format!("{status} ")), "{text}");
        assert!(!text.contains(DUMMY_KEY), "{text}");
        assert!(!text.contains("ApiKey "), "{text}");
        assert_eq!(server.request_count(), 1, "only the token exchange is sent");
    }
}

#[test]
fn the_probe_request_and_report_debug_never_prints_the_key() {
    let request = probe_request();
    let debug = format!("{request:?}");
    assert!(debug.contains("CredentialProbeRequest"), "{debug}");
    assert!(debug.contains("Intervals"), "{debug}");
    assert!(!debug.contains(DUMMY_KEY), "{debug}");

    let report = sb_ports::CredentialProbeReport {
        outcome: CredentialProbeOutcome::Failed,
        http_status: None,
        error_text: Some("network unreachable".to_string()),
    };
    let debug = format!("{report:?}");
    assert!(debug.contains("Failed"), "{debug}");
    assert!(!debug.contains(DUMMY_KEY), "{debug}");
    for outcome in CredentialProbeOutcome::ALL {
        assert!(!outcome.word().is_empty());
    }
}
