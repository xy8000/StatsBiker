//! BE-65 acceptance tests for the remote activity read over the local fake
//! server (SYNC-05, Q45 = a, D-V4-17, NFR-64).
//!
//! Every test points `IntervalsUpload` at a `sb_testkit::FakeIntervalsServer`
//! bound to `127.0.0.1:0`; no test opens a non-loopback socket. The documented
//! read is `GET /api/v1/activity/{id}` (Intervals.icu OpenAPI at
//! `https://intervals.icu/api/v1/docs`, read 2026-12-22): 200 → the documented
//! `Activity` (`name`, `start_date`, `elapsed_time`), 404 → `exists: false`,
//! any other answer → `PortError::RemoteRead` with the key stripped.

use std::time::{Duration, Instant};

use sb_adapter_sync::IntervalsUpload;
use sb_ports::{ActivityRequest, PortError, RemoteActivityPort, Secret, SyncDestination};
use sb_testkit::{FakeAnswer, FakeIntervalsServer};

/// The obvious dummy of §2.3 item 12 — never a real key.
const DUMMY_KEY: &str = "test-key-not-real";
const REMOTE_ID: &str = "i55751783";
const START: &str = "2026-12-22T15:30:05.000Z";
const START_MS: i64 = 1_797_953_405_000;

fn request() -> ActivityRequest {
    ActivityRequest {
        destination: SyncDestination::Intervals,
        remote_id: REMOTE_ID.to_string(),
        api_key: Secret::new(DUMMY_KEY),
    }
}

fn reader(server: &FakeIntervalsServer) -> IntervalsUpload {
    IntervalsUpload::new(server.base_url())
}

#[test]
fn a_200_answer_maps_to_the_documented_activity_and_the_request_is_a_get() {
    let server = FakeIntervalsServer::start();
    server.script_activity(REMOTE_ID, "Sweet spot", START, 2_530);

    let activity = reader(&server)
        .fetch_activity(&request())
        .expect("a 200 answer is the documented activity");

    assert!(activity.exists);
    assert_eq!(activity.name.as_deref(), Some("Sweet spot"));
    assert_eq!(activity.start_epoch_ms, Some(START_MS));
    assert_eq!(activity.duration_ms, Some(2_530_000));

    assert_eq!(server.request_count(), 1);
    assert_eq!(server.answers_remaining(), 0);
    let captured = server.last_request().expect("the read was captured");
    assert_eq!(captured.method, "GET");
    assert_eq!(captured.path, "/api/v1/activity/i55751783");
    assert_eq!(
        captured.query, "",
        "the single-activity read carries no query"
    );
    assert_eq!(
        captured.header("authorization"),
        Some("Basic QVBJX0tFWTp0ZXN0LWtleS1ub3QtcmVhbA=="),
        "the documented HTTP Basic API_KEY:<key> header"
    );
    assert!(!format!("{captured:?}").contains(DUMMY_KEY));
}

#[test]
fn a_404_answer_is_an_activity_that_no_longer_exists() {
    let server = FakeIntervalsServer::start();
    server.script_activity_missing();

    let activity = reader(&server)
        .fetch_activity(&request())
        .expect("404 is an answer, not a failure");

    assert!(!activity.exists);
    assert_eq!(activity.name, None);
    assert_eq!(activity.start_epoch_ms, None);
    assert_eq!(activity.duration_ms, None);
    let captured = server.last_request().expect("the read was captured");
    assert_eq!(captured.method, "GET");
    assert_eq!(captured.path, "/api/v1/activity/i55751783");
}

#[test]
fn an_edited_activity_name_and_start_are_read_as_the_destination_reports_them() {
    let server = FakeIntervalsServer::start();
    server.script_activity(REMOTE_ID, "Sweet Spot (edited)", START, 2_700);

    let activity = reader(&server)
        .fetch_activity(&request())
        .expect("a 200 answer");

    assert_eq!(activity.name.as_deref(), Some("Sweet Spot (edited)"));
    assert_eq!(activity.start_epoch_ms, Some(START_MS));
    assert_eq!(activity.duration_ms, Some(2_700_000));
}

#[test]
fn a_401_a_500_and_other_statuses_are_remote_read_errors_with_the_key_stripped() {
    for (status, body) in [
        (
            401u16,
            format!("401 Unauthorized: API_KEY:{DUMMY_KEY} rejected"),
        ),
        (403, "403 Forbidden".to_string()),
        (500, "500 Internal Server Error".to_string()),
        (429, "429 Too Many Requests".to_string()),
    ] {
        let server = FakeIntervalsServer::start();
        server.script(FakeAnswer::new(status, body));

        let error = reader(&server)
            .fetch_activity(&request())
            .expect_err("a non-200/404 answer is a failed read");

        assert!(
            matches!(error, PortError::RemoteRead(_)),
            "status {status}: got {error:?}"
        );
        let text = error.to_string();
        assert!(text.contains(&status.to_string()), "{text}");
        assert!(
            !text.contains(DUMMY_KEY),
            "the key must not survive into a read error: {text}"
        );
        assert!(!format!("{error:?}").contains(DUMMY_KEY), "{error:?}");
    }
}

#[test]
fn a_200_that_is_not_the_documented_activity_is_a_failed_read() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::status(200));

    let error = reader(&server)
        .fetch_activity(&request())
        .expect_err("an empty 200 body is not the documented activity");
    assert!(matches!(error, PortError::RemoteRead(_)), "got {error:?}");
    assert!(error.to_string().contains("not the documented activity"));
}

#[test]
fn a_timeout_is_a_failed_read_and_reproducible_under_two_seconds() {
    let server = FakeIntervalsServer::start();
    server.script_timeout();
    let client = reader(&server).with_timeout(Duration::from_millis(250));

    let started = Instant::now();
    let error = client
        .fetch_activity(&request())
        .expect_err("no answer is a failed read");
    let elapsed = started.elapsed();

    assert!(matches!(error, PortError::RemoteRead(_)), "got {error:?}");
    assert!(!error.to_string().contains(DUMMY_KEY), "{error}");
    assert!(
        elapsed < Duration::from_secs(2),
        "the scripted timeout must reproduce under two seconds, took {elapsed:?}"
    );
    assert_eq!(server.request_count(), 1);
}

#[test]
fn a_refused_connection_is_a_failed_read() {
    let mut server = FakeIntervalsServer::start();
    server.refuse_connections();

    let error = reader(&server)
        .fetch_activity(&request())
        .expect_err("a refused connection is a failed read");
    assert!(matches!(error, PortError::RemoteRead(_)), "got {error:?}");
    assert!(!error.to_string().contains(DUMMY_KEY), "{error}");
}

#[test]
fn an_empty_base_url_or_remote_id_fails_before_any_request() {
    let client = IntervalsUpload::new("   ");
    let error = client
        .fetch_activity(&request())
        .expect_err("an empty base URL can make no request");
    assert!(matches!(error, PortError::Unavailable(_)), "got {error:?}");
    assert!(error.is_permanent());

    let server = FakeIntervalsServer::start();
    let mut blank = request();
    blank.remote_id = "   ".to_string();
    let error = reader(&server)
        .fetch_activity(&blank)
        .expect_err("an empty remote id can make no request");
    assert!(matches!(error, PortError::RemoteRead(_)), "got {error:?}");
    assert!(error.to_string().contains("empty"), "{error}");
    assert_eq!(server.request_count(), 0, "no request left the client");
}

#[test]
fn the_remote_id_is_percent_encoded_as_one_path_segment() {
    let server = FakeIntervalsServer::start();
    server.script_activity("i1", "Odd", START, 1);

    let mut odd = request();
    odd.remote_id = "a/b c".to_string();
    let activity = reader(&server)
        .fetch_activity(&odd)
        .expect("the encoded path is answered");
    assert!(activity.exists);
    let captured = server.last_request().expect("the read was captured");
    assert_eq!(captured.path, "/api/v1/activity/a%2Fb%20c");
}

#[test]
fn the_configured_timeout_and_base_url_are_the_upload_client_s_own() {
    let server = FakeIntervalsServer::start();
    let client = reader(&server).with_timeout(Duration::from_millis(400));
    assert_eq!(client.base_url(), server.base_url());
    assert_eq!(client.timeout(), Duration::from_millis(400));
    assert_eq!(sb_adapter_sync::upload::ACTIVITY_PATH, "/api/v1/activity");
}
