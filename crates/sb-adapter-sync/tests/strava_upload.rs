//! BE-80 acceptance tests for the Strava upload client over the local fake
//! server (SYNC-11, D-V4-4, D-V4-10, Q45 = a, NFR-64).
//!
//! Every test points `StravaUpload` at a `sb_testkit::FakeIntervalsServer`
//! bound to `127.0.0.1:0`; no test opens a non-loopback socket and no Strava
//! credential lives anywhere: the token is the obvious dummy of §2.3 item 12,
//! asserted through the fake's `assert_bearer_auth` and never printed.

use std::time::{Duration, Instant};

use sb_adapter_sync::StravaUpload;
use sb_domain::RideId;
use sb_ports::{
    PortError, Secret, SyncDestination, UploadOutcome, UploadPort, UploadReport, UploadRequest,
};
use sb_testkit::{FakeAnswer, FakeIntervalsServer, strava_upload_created_body};

/// The obvious dummy of §2.3 item 12 — never a real token.
const DUMMY_TOKEN: &str = "test-token-not-real";
const RIDE_ID: &str = "ride-0001";
const EXTERNAL_ID: &str = "statsbiker:ride-0001";
const FILE_NAME: &str = "ride-0001.fit";
const ACTIVITY_NAME: &str = "Sweet spot";
const UPLOAD_ID: &str = "2847193642";
const FIT_BYTES: &[u8] = b"\x0e\x10\x00\x00FIT-test-payload-of-ride-0001\x00\x00";

/// The documented rate-limited answer's `Date`: 1970-01-02T20:11:05Z — the
/// next quarter-hour boundary is 235 s away, midnight UTC is 13 735 s away
/// (the adapter reads the wait off this header, not off the local clock).
const RATE_LIMIT_DATE: &str = "Fri, 02 Jan 1970 20:11:05 GMT";

fn upload_request() -> UploadRequest {
    UploadRequest {
        destination: SyncDestination::Strava,
        ride_id: RideId::new(RIDE_ID).expect("a valid ride id"),
        external_id: EXTERNAL_ID.to_string(),
        file_name: FILE_NAME.to_string(),
        fit_bytes: FIT_BYTES.to_vec(),
        fields: sb_ports::UploadFields {
            name: Some(ACTIVITY_NAME.to_string()),
            description: None,
            private: None,
            sport_type: None,
        },
        api_key: Secret::new(DUMMY_TOKEN),
    }
}

fn uploader(server: &FakeIntervalsServer) -> StravaUpload {
    StravaUpload::new(server.base_url())
}

fn run(server: &FakeIntervalsServer) -> UploadReport {
    uploader(server)
        .upload(&upload_request())
        .expect("an HTTP answer is an upload report, not a port error")
}

#[test]
fn a_201_answer_is_uploaded_with_the_upload_id_and_the_documented_request() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::strava_upload_created(UPLOAD_ID));

    let report = run(&server);

    assert_eq!(report.outcome, UploadOutcome::Uploaded);
    assert_eq!(report.http_status, Some(201));
    assert_eq!(
        report.remote_id.as_deref(),
        Some(UPLOAD_ID),
        "the upload id is the remote id (SYNC-11)"
    );
    assert_eq!(report.retry_after_s, None);
    assert_eq!(report.error_text, None);

    assert_eq!(server.request_count(), 1);
    assert_eq!(server.answers_remaining(), 0);
    let request = server.last_request().expect("the upload was captured");
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/api/v3/uploads");
    request.assert_bearer_auth(DUMMY_TOKEN);
    assert_eq!(request.form_field("data_type").as_deref(), Some("fit"));
    assert_eq!(
        request.form_field("external_id").as_deref(),
        Some(EXTERNAL_ID)
    );
    assert_eq!(request.form_field("name").as_deref(), Some(ACTIVITY_NAME));
    request.assert_file_part(FIT_BYTES);
    let part = request.file_part().expect("the file part");
    assert_eq!(part.filename.as_deref(), Some(FILE_NAME));
    assert_eq!(
        part.content_type.as_deref(),
        Some("application/octet-stream")
    );
    // The captured request's Debug never prints the token.
    let debug = format!("{request:?}");
    assert!(!debug.contains(DUMMY_TOKEN), "{debug}");
    assert!(strava_upload_created_body(UPLOAD_ID).contains(UPLOAD_ID));
}

#[test]
fn a_201_with_a_processing_error_is_permanent_and_never_echoes_the_token() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::strava_upload_error(
        UPLOAD_ID,
        "Test_Ride.fit duplicate of activity 21234316 — token test-token-not-real echoed",
    ));

    let report = run(&server);

    assert_eq!(report.outcome, UploadOutcome::Permanent);
    assert_eq!(report.http_status, Some(201));
    assert_eq!(report.remote_id, None);
    assert_eq!(report.retry_after_s, None);
    let text = report.error_text.expect("the processing error is reported");
    assert!(text.contains("duplicate of activity"), "{text}");
    assert!(
        !text.contains(DUMMY_TOKEN),
        "the token is redacted out of the error text: {text}"
    );
    assert!(text.contains("••••"), "{text}");
}

#[test]
fn a_429_rate_limit_answer_sets_the_wait_to_the_next_quarter_hour() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::strava_upload_rate_limited(
        "600,30000",
        "692,29300",
        RATE_LIMIT_DATE,
    ));

    let report = run(&server);

    assert_eq!(report.outcome, UploadOutcome::RateLimited);
    assert_eq!(report.http_status, Some(429));
    assert_eq!(report.remote_id, None);
    assert_eq!(
        report.retry_after_s,
        Some(235),
        "20:11:05Z waits until the 20:15:00Z window reset"
    );
    assert!(report.error_text.is_some());
}

#[test]
fn a_429_with_the_daily_budget_exhausted_waits_for_midnight_utc() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::strava_upload_rate_limited(
        "600,30000",
        "692,30000",
        RATE_LIMIT_DATE,
    ));

    let report = run(&server);

    assert_eq!(report.outcome, UploadOutcome::RateLimited);
    assert_eq!(
        report.retry_after_s,
        Some(13_735),
        "the daily window resets at midnight UTC"
    );
}

#[test]
fn a_retry_after_header_on_a_429_is_honoured_before_the_rate_limit_headers() {
    let server = FakeIntervalsServer::start();
    server.script(
        FakeAnswer::strava_upload_rate_limited("600,30000", "692,29300", RATE_LIMIT_DATE)
            .with_header("Retry-After", "120"),
    );

    let report = run(&server);

    assert_eq!(report.outcome, UploadOutcome::RateLimited);
    assert_eq!(report.retry_after_s, Some(120));
}

#[test]
fn a_429_without_the_rate_limit_headers_names_no_wait_and_the_ladder_decides() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::status(429));

    let report = run(&server);

    assert_eq!(report.outcome, UploadOutcome::RateLimited);
    assert_eq!(report.http_status, Some(429));
    assert_eq!(
        report.retry_after_s, None,
        "no header pair and no Retry-After: the caller's ladder decides"
    );
}

#[test]
fn unauthorized_401_and_forbidden_403_are_auth_rejected_without_a_retry_hint() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::status(401));
    server.script(
        FakeAnswer::new(403, r#"{"message":"forbidden"}"#).with_header("Retry-After", "120"),
    );
    let client = uploader(&server);

    for status in [401, 403] {
        let report = client.upload(&upload_request()).expect("auth report");
        assert_eq!(report.outcome, UploadOutcome::AuthRejected, "{status}");
        assert_eq!(report.http_status, Some(status));
        assert_eq!(report.remote_id, None);
        assert_eq!(report.retry_after_s, None);
        assert!(report.error_text.is_some());
    }
}

#[test]
fn server_errors_are_retryable_a_400_is_permanent_and_a_timeout_is_unreachable() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::status(500));
    server.script(FakeAnswer::new(400, r#"{"message":"malformed file"}"#));
    let client = uploader(&server);

    let server_error = client.upload(&upload_request()).expect("500 report");
    assert_eq!(server_error.outcome, UploadOutcome::Retryable);
    assert_eq!(server_error.http_status, Some(500));
    assert_eq!(server_error.retry_after_s, None);

    let bad_request = client.upload(&upload_request()).expect("400 report");
    assert_eq!(bad_request.outcome, UploadOutcome::Permanent);
    assert_eq!(bad_request.http_status, Some(400));
    assert_eq!(bad_request.retry_after_s, None);

    let slow = FakeIntervalsServer::start();
    slow.script_timeout();
    let started = Instant::now();
    let timed_out = StravaUpload::new(slow.base_url())
        .with_timeout(Duration::from_millis(250))
        .upload(&upload_request())
        .expect("a timeout is a report");
    assert_eq!(timed_out.outcome, UploadOutcome::Unreachable);
    assert_eq!(timed_out.http_status, None);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "the scripted timeout stays under two seconds (D-V4-17)"
    );
}

#[test]
fn an_empty_base_url_and_a_foreign_destination_are_port_errors_before_any_request() {
    let empty = StravaUpload::new("   ");
    let error = empty
        .upload(&upload_request())
        .expect_err("an empty base URL cannot upload");
    assert!(matches!(error, PortError::Unavailable(_)), "got {error:?}");

    let server = FakeIntervalsServer::start();
    let mut request = upload_request();
    request.destination = SyncDestination::Intervals;
    let error = uploader(&server)
        .upload(&request)
        .expect_err("the Strava client uploads to the strava destination only");
    assert!(matches!(error, PortError::Unavailable(_)), "got {error:?}");
    assert_eq!(
        server.request_count(),
        0,
        "no request is sent for a foreign destination"
    );
}

#[test]
fn the_form_and_bearer_helpers_see_what_they_should_and_nothing_else() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::strava_upload_created("upload-abc"));
    let report = run(&server);
    // A non-numeric upload id still becomes the remote id (id_str first; the
    // helper writes 0 as the numeric `id` for a non-numeric id).
    assert_eq!(report.outcome, UploadOutcome::Uploaded);
    assert_eq!(report.remote_id.as_deref(), Some("upload-abc"));
    let request = server.last_request().expect("the upload was captured");
    assert!(request.has_bearer_auth(DUMMY_TOKEN));
    assert!(!request.has_bearer_auth("another-token"));
    assert_eq!(
        request.form_field("no-such-field"),
        None,
        "an absent form field reads None"
    );
}

#[test]
fn the_default_base_url_is_stravas_and_the_client_debug_prints_no_token() {
    let client = StravaUpload::new(sb_adapter_sync::strava::DEFAULT_BASE_URL);
    assert_eq!(client.base_url(), "https://www.strava.com");
    assert_eq!(client.timeout(), Duration::from_secs(30));
    let debug = format!("{client:?}");
    assert!(debug.contains("StravaUpload"), "{debug}");
    assert!(!debug.contains(DUMMY_TOKEN), "{debug}");
    let request = upload_request();
    let debug = format!("{request:?}");
    assert!(!debug.contains(DUMMY_TOKEN), "{debug}");
}

#[test]
fn the_mapped_fields_arrive_as_the_adapters_own_documented_form_fields() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::strava_upload_created(UPLOAD_ID));
    let mut request = upload_request();
    request.fields = sb_ports::UploadFields {
        name: Some(ACTIVITY_NAME.to_string()),
        description: Some("Sweet Spot 3 × 20 · 45 min".to_string()),
        private: Some(true),
        sport_type: Some("Ride".to_string()),
    };
    let report = uploader(&server).upload(&request).expect("upload report");
    assert_eq!(report.outcome, UploadOutcome::Uploaded);
    let captured = server.last_request().expect("the upload was captured");
    assert_eq!(
        captured.form_field("name").as_deref(),
        Some(ACTIVITY_NAME),
        "the name mapping is the form's name field"
    );
    assert_eq!(
        captured.form_field("description").as_deref(),
        Some("Sweet Spot 3 × 20 · 45 min"),
        "the description mapping is the form's description field"
    );
    assert_eq!(
        captured.form_field("visibility").as_deref(),
        Some("only_me"),
        "the privacy mapping is the documented visibility restriction"
    );
    assert_eq!(
        captured.form_field("sport_type").as_deref(),
        Some("Ride"),
        "the sport type mapping is the form's sport_type field"
    );
    // The fixed parts are still there: data_type, external_id and the file.
    assert_eq!(captured.form_field("data_type").as_deref(), Some("fit"));
    assert_eq!(
        captured.form_field("external_id").as_deref(),
        Some(EXTERNAL_ID)
    );
    captured.assert_file_part(FIT_BYTES);
}

#[test]
fn an_opted_out_field_is_absent_from_the_strava_request() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::strava_upload_created(UPLOAD_ID));
    let mut request = upload_request();
    request.fields = sb_ports::UploadFields {
        name: None,
        description: None,
        private: None,
        sport_type: None,
    };
    let report = uploader(&server).upload(&request).expect("upload report");
    assert_eq!(report.outcome, UploadOutcome::Uploaded);
    let captured = server.last_request().expect("the upload was captured");
    for field in ["name", "description", "visibility", "sport_type"] {
        assert_eq!(
            captured.form_field(field),
            None,
            "the opted-out field {field} is absent from the request"
        );
        assert!(
            !captured.part_names().contains(&field),
            "no part named {field} is sent: {:?}",
            captured.part_names()
        );
    }
    assert_eq!(captured.form_field("data_type").as_deref(), Some("fit"));
    assert_eq!(
        captured.form_field("external_id").as_deref(),
        Some(EXTERNAL_ID)
    );
    captured.assert_file_part(FIT_BYTES);
}
