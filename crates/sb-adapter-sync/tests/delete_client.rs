//! SYNC-13, Q48 = c (issue 417) — the Intervals.icu remote delete client over
//! the local fake server (D-V4-17, NFR-64).
//!
//! Every test points `IntervalsUpload` at a `sb_testkit::FakeIntervalsServer`
//! bound to `127.0.0.1:0`; no test opens a non-loopback socket. The request
//! assertions read the fake's captured `DELETE /api/v1/activity/{id}` with
//! Basic `API_KEY:<dummy>`, and no assertion message ever prints the dummy key
//! or the `Authorization` header.

use std::time::{Duration, Instant};

use sb_adapter_sync::IntervalsUpload;
use sb_ports::{
    ActivityRequest, PortError, RemoteDeleteOutcome, RemoteDeletePort, Secret, SyncDestination,
};
use sb_testkit::{FakeAnswer, FakeIntervalsServer};

/// The obvious dummy of §2.3 item 12 — never a real key.
const DUMMY_KEY: &str = "test-key-not-real";
/// `base64("API_KEY:test-key-not-real")` — the credential form the header
/// carries; a test that plants it in a response body proves the redaction.
const DUMMY_KEY_BASE64: &str = "QVBJX0tFWTp0ZXN0LWtleS1ub3QtcmVhbA==";
const REMOTE_ID: &str = "i55751783";

fn request(remote_id: &str) -> ActivityRequest {
    ActivityRequest {
        destination: SyncDestination::Intervals,
        remote_id: remote_id.to_string(),
        api_key: Secret::new(DUMMY_KEY),
    }
}

fn deleter(server: &FakeIntervalsServer) -> IntervalsUpload {
    IntervalsUpload::new(server.base_url())
}

/// SYNC-13, Q48 = c: a 200 `ActivityId` answer is `Deleted`, one
/// `DELETE /api/v1/activity/{id}` with Basic `API_KEY:<key>` was sent, and no
/// error text is carried.
#[test]
fn sync13_a_200_delete_is_deleted_with_the_documented_request() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(200, format!(r#"{{"id":"{REMOTE_ID}"}}"#)));

    let report = deleter(&server)
        .delete_activity(&request(REMOTE_ID))
        .expect("an HTTP answer is a report, not a port error");

    assert_eq!(report.outcome, RemoteDeleteOutcome::Deleted);
    assert_eq!(report.http_status, Some(200));
    assert_eq!(report.error_text, None);
    assert_eq!(server.request_count(), 1);
    let captured = server.last_request().expect("the delete was captured");
    assert_eq!(captured.method, "DELETE");
    assert_eq!(captured.path, "/api/v1/activity/i55751783");
    assert_eq!(captured.query, "");
    captured.assert_basic_auth(DUMMY_KEY);
    assert_eq!(captured.body(), b"");
}

/// SYNC-13, Q48 = c: a 204 no-content answer is `Deleted` too.
#[test]
fn sync13_a_204_delete_is_deleted() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::status(204));

    let report = deleter(&server)
        .delete_activity(&request(REMOTE_ID))
        .unwrap();
    assert_eq!(report.outcome, RemoteDeleteOutcome::Deleted);
    assert_eq!(report.http_status, Some(204));
    assert_eq!(report.error_text, None);
}

/// SYNC-13, Q48 = c: 404 means the remote copy is already gone — `AlreadyGone`
/// with no error text.
#[test]
fn sync13_a_404_delete_is_already_gone() {
    let server = FakeIntervalsServer::start();
    server.script_status(404);

    let report = deleter(&server)
        .delete_activity(&request(REMOTE_ID))
        .unwrap();
    assert_eq!(report.outcome, RemoteDeleteOutcome::AlreadyGone);
    assert_eq!(report.http_status, Some(404));
    assert_eq!(report.error_text, None);
}

/// SYNC-13, Q48 = c: 401 and 403 are `AuthRejected`, and the error text
/// strips the key, the `API_KEY:<key>` form and the Authorization value.
#[test]
fn sync13_a_401_or_403_delete_is_auth_rejected_and_redacts_the_key() {
    for status in [401u16, 403] {
        let server = FakeIntervalsServer::start();
        server.script(FakeAnswer::new(
            status,
            format!("rejected key {DUMMY_KEY} / API_KEY:{DUMMY_KEY} / Basic {DUMMY_KEY_BASE64}"),
        ));

        let report = deleter(&server)
            .delete_activity(&request(REMOTE_ID))
            .unwrap();

        assert_eq!(report.outcome, RemoteDeleteOutcome::AuthRejected);
        assert_eq!(report.http_status, Some(status));
        let text = report.error_text.expect("the refusal keeps a reason");
        assert!(text.contains(&status.to_string()), "{text}");
        assert!(!text.contains(DUMMY_KEY), "key leaked: {text}");
        assert!(
            !text.contains(DUMMY_KEY_BASE64),
            "credentials leaked: {text}"
        );
        assert!(text.contains("••••"), "the key is replaced: {text}");
    }
}

/// SYNC-13, Q48 = c: a 429 is `RateLimited` with the redacted error text.
#[test]
fn sync13_a_429_delete_is_rate_limited() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::retry_after_seconds(30));

    let report = deleter(&server)
        .delete_activity(&request(REMOTE_ID))
        .unwrap();
    assert_eq!(report.outcome, RemoteDeleteOutcome::RateLimited);
    assert_eq!(report.http_status, Some(429));
    let text = report.error_text.expect("the rate limit keeps a reason");
    assert!(text.contains("429"), "{text}");
    assert!(!text.contains(DUMMY_KEY), "key leaked: {text}");
}

/// SYNC-13, Q48 = c: any other status (500, an unexpected 302) is `Failed`
/// with the status and the redacted error line.
#[test]
fn sync13_a_500_or_unexpected_status_is_failed() {
    for status in [500u16, 302] {
        let server = FakeIntervalsServer::start();
        server.script(FakeAnswer::new(status, format!("boom {DUMMY_KEY}")));

        let report = deleter(&server)
            .delete_activity(&request(REMOTE_ID))
            .unwrap();

        assert_eq!(report.outcome, RemoteDeleteOutcome::Failed);
        assert_eq!(report.http_status, Some(status));
        let text = report.error_text.expect("the failure keeps a reason");
        assert!(text.contains(&status.to_string()), "{text}");
        assert!(!text.contains(DUMMY_KEY), "key leaked: {text}");
        assert_eq!(server.request_count(), 1, "the adapter never retries");
    }
}

/// SYNC-13, Q48 = c: a timeout is `Failed` with no HTTP status and a redacted
/// error line; the adapter makes exactly one attempt.
#[test]
fn sync13_a_timeout_delete_is_failed_with_no_status() {
    let server = FakeIntervalsServer::start();
    server.script_timeout();
    let started = Instant::now();

    let report = deleter(&server)
        .with_timeout(Duration::from_millis(250))
        .delete_activity(&request(REMOTE_ID))
        .expect("a transport failure is a report");

    assert!(
        started.elapsed() < Duration::from_secs(3),
        "the timeout budget bounds the call"
    );
    assert_eq!(report.outcome, RemoteDeleteOutcome::Failed);
    assert_eq!(report.http_status, None);
    let text = report.error_text.expect("the failure keeps a reason");
    assert!(text.contains("delete request failed"), "{text}");
    assert!(!text.contains(DUMMY_KEY), "key leaked: {text}");
    assert_eq!(server.request_count(), 1);
}

/// SYNC-13, Q48 = c: a refused connection is `Failed` with no HTTP status and
/// the redacted transport error.
#[test]
fn sync13_a_refused_connection_is_failed_with_no_status() {
    let mut server = FakeIntervalsServer::start();
    let base = server.base_url();
    server.refuse_connections();

    let report = IntervalsUpload::new(&base)
        .delete_activity(&request(REMOTE_ID))
        .expect("a refused connection is a report");

    assert_eq!(report.outcome, RemoteDeleteOutcome::Failed);
    assert_eq!(report.http_status, None);
    assert!(report.error_text.is_some());
}

/// SYNC-13, Q48 = c: the client refuses a request it cannot even attempt —
/// another destination, an empty base URL, an empty remote id — as a loud
/// `PortError`, and percent-encodes a reserved character in the remote id.
#[test]
fn sync13_an_unattemptable_delete_is_a_port_error_and_the_path_is_encoded() {
    let server = FakeIntervalsServer::start();
    let client = deleter(&server);

    let mut foreign = request(REMOTE_ID);
    foreign.destination = SyncDestination::Strava;
    assert!(matches!(
        client.delete_activity(&foreign),
        Err(PortError::Unavailable(_))
    ));

    assert!(matches!(
        client.delete_activity(&request("   ")),
        Err(PortError::Unavailable(_))
    ));
    assert_eq!(server.request_count(), 0, "no request left the client");

    let empty_base = IntervalsUpload::new("");
    assert!(matches!(
        empty_base.delete_activity(&request(REMOTE_ID)),
        Err(PortError::Unavailable(_))
    ));

    server.script(FakeAnswer::status(200));
    let report = client.delete_activity(&request("i/55 7")).unwrap();
    assert_eq!(report.outcome, RemoteDeleteOutcome::Deleted);
    let captured = server.last_request().expect("the encoded request");
    assert_eq!(captured.path, "/api/v1/activity/i%2F55%207");
}
