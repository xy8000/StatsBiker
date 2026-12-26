//! BE-55 acceptance tests for the Intervals.icu upload client over the local
//! fake server (Q45 = a, D-V4-17, NFR-64).
//!
//! Every test points `IntervalsUpload` at a `sb_testkit::FakeIntervalsServer`
//! bound to `127.0.0.1:0`; no test opens a non-loopback socket. The assertions
//! on the captured request use the fake's helpers (`external_id`, the `file`
//! part bytes, Basic `API_KEY:<dummy>`), and no assertion message ever prints
//! the dummy key or the `Authorization` header.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sb_adapter_sync::IntervalsUpload;
use sb_domain::RideId;
use sb_ports::{
    ActivityRequest, CredentialProbePort, CredentialProbeRequest, PortError, RemoteActivityPort,
    Secret, SyncDestination, UploadOutcome, UploadPort, UploadReport, UploadRequest,
};
use sb_testkit::{
    FakeAnswer, FakeIntervalsServer, upload_already_exists_body, upload_created_body,
};

/// The obvious dummy of §2.3 item 12 — never a real key.
const DUMMY_KEY: &str = "test-key-not-real";
/// `base64("API_KEY:test-key-not-real")` — the credential form the header
/// carries; a test that plants it in a response body proves the redaction.
const DUMMY_KEY_BASE64: &str = "QVBJX0tFWTp0ZXN0LWtleS1ub3QtcmVhbA==";
const RIDE_ID: &str = "ride-0001";
const EXTERNAL_ID: &str = "statsbiker:ride-0001";
const FILE_NAME: &str = "2026-12-22_1530_sweet-spot.fit";
const ACTIVITY_NAME: &str = "Sweet spot";
const FIT_BYTES: &[u8] = b"\x0e\x10\x00\x00FIT-test-payload-of-ride-0001\x00\x00";

fn upload_request() -> UploadRequest {
    UploadRequest {
        destination: SyncDestination::Intervals,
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
        api_key: Secret::new(DUMMY_KEY),
    }
}

fn uploader(server: &FakeIntervalsServer) -> IntervalsUpload {
    IntervalsUpload::new(server.base_url())
}

fn run(server: &FakeIntervalsServer) -> UploadReport {
    uploader(server)
        .upload(&upload_request())
        .expect("an HTTP answer is an upload report, not a port error")
}

#[test]
fn a_201_answer_is_uploaded_with_the_remote_id_and_the_documented_request() {
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i55751783");

    let report = run(&server);

    assert_eq!(report.outcome, UploadOutcome::Uploaded);
    assert_eq!(report.http_status, Some(201));
    assert_eq!(report.remote_id.as_deref(), Some("i55751783"));
    assert_eq!(report.retry_after_s, None);
    assert_eq!(report.error_text, None);

    assert_eq!(server.request_count(), 1);
    assert_eq!(server.answers_remaining(), 0);
    let request = server.last_request().expect("the upload was captured");
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/api/v1/athlete/0/activities");
    request.assert_external_id(RIDE_ID);
    assert_eq!(request.external_id().as_deref(), Some(EXTERNAL_ID));
    assert_eq!(request.query_param("name").as_deref(), Some(ACTIVITY_NAME));
    assert_eq!(request.part_names(), vec!["file"]);
    request.assert_file_part(FIT_BYTES);
    request.assert_basic_auth(DUMMY_KEY);
    let part = request.file_part().expect("the file part");
    assert_eq!(part.filename.as_deref(), Some(FILE_NAME));
    assert_eq!(
        part.content_type.as_deref(),
        Some("application/octet-stream")
    );
    assert!(
        report.error_text.is_none(),
        "a created upload carries no error text"
    );
}

#[test]
fn a_200_all_dups_answer_is_already_synced_and_a_retry_sends_the_same_external_id() {
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i55751783");
    server.script_already_exists("i55751783");
    let client = uploader(&server);

    let first = client.upload(&upload_request()).expect("first attempt");
    assert_eq!(first.outcome, UploadOutcome::Uploaded);
    assert_eq!(first.remote_id.as_deref(), Some("i55751783"));

    let second = client.upload(&upload_request()).expect("retry attempt");
    assert_eq!(second.outcome, UploadOutcome::AlreadySynced);
    assert_eq!(second.http_status, Some(200));
    assert_eq!(second.remote_id.as_deref(), Some("i55751783"));
    assert_eq!(second.retry_after_s, None);
    assert_eq!(second.error_text, None);

    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    for request in &requests {
        request.assert_external_id(RIDE_ID);
        request.assert_file_part(FIT_BYTES);
        request.assert_basic_auth(DUMMY_KEY);
    }
    assert!(upload_created_body("i55751783").contains("activities"));
    assert!(
        upload_already_exists_body("i55751783").contains(r#""activities":[]"#),
        "the all-dups body carries no new activity"
    );
}

#[test]
fn unauthorized_401_and_forbidden_403_are_auth_rejected_without_a_retry_hint() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::status(401));
    server.script(
        FakeAnswer::new(403, r#"{"message":"forbidden for this athlete"}"#)
            .with_header("Retry-After", "120"),
    );
    let client = uploader(&server);

    let unauthorized = client.upload(&upload_request()).expect("401 report");
    assert_eq!(unauthorized.outcome, UploadOutcome::AuthRejected);
    assert_eq!(unauthorized.http_status, Some(401));
    assert_eq!(unauthorized.remote_id, None);
    assert_eq!(
        unauthorized.retry_after_s, None,
        "an auth refusal carries no retry hint"
    );
    let text = unauthorized.error_text.expect("the status line");
    assert!(text.contains("401"), "{text}");
    assert!(text.contains("Unauthorized"), "{text}");

    let forbidden = client.upload(&upload_request()).expect("403 report");
    assert_eq!(forbidden.outcome, UploadOutcome::AuthRejected);
    assert_eq!(forbidden.http_status, Some(403));
    assert_eq!(
        forbidden.retry_after_s, None,
        "the adapter ignores Retry-After on an auth refusal"
    );
    let text = forbidden.error_text.expect("the status line and body");
    assert!(text.contains("403"), "{text}");
    assert!(text.contains("forbidden for this athlete"), "{text}");
}

#[test]
fn a_429_with_retry_after_seconds_is_rate_limited_with_the_seconds() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::retry_after_seconds(120));

    let report = run(&server);

    assert_eq!(report.outcome, UploadOutcome::RateLimited);
    assert_eq!(report.http_status, Some(429));
    assert_eq!(report.retry_after_s, Some(120));
    assert_eq!(report.remote_id, None);
    let text = report.error_text.expect("the status line");
    assert!(text.contains("429"), "{text}");
}

#[test]
fn a_429_with_an_http_date_retry_after_is_rate_limited_with_the_seconds() {
    let server = FakeIntervalsServer::start();
    let target = SystemTime::now() + Duration::from_secs(120);
    let http_date = format_http_date(target);
    server.script(FakeAnswer::retry_after_http_date(http_date.clone()));

    let report = run(&server);

    assert_eq!(report.outcome, UploadOutcome::RateLimited);
    assert_eq!(report.http_status, Some(429));
    let seconds = report
        .retry_after_s
        .expect("the HTTP-date parsed into seconds");
    assert!(
        (90..=120).contains(&seconds),
        "expected about 120 s until {http_date}, got {seconds}"
    );
    assert!(report.error_text.expect("status line").contains("429"));
}

#[test]
fn a_5xx_answer_is_retryable_with_the_status_line_and_message() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(500, r#"{"message":"boom in the upload"}"#));
    server.script_status(503);
    let client = uploader(&server);

    let failed = client.upload(&upload_request()).expect("500 report");
    assert_eq!(failed.outcome, UploadOutcome::Retryable);
    assert_eq!(failed.http_status, Some(500));
    assert_eq!(failed.remote_id, None);
    assert_eq!(failed.retry_after_s, None);
    let text = failed.error_text.expect("the status line and the message");
    assert!(text.contains("500"), "{text}");
    assert!(text.contains("Internal Server Error"), "{text}");
    assert!(text.contains("boom in the upload"), "{text}");

    let unavailable = client.upload(&upload_request()).expect("503 report");
    assert_eq!(unavailable.outcome, UploadOutcome::Retryable);
    assert_eq!(unavailable.http_status, Some(503));
    let text = unavailable.error_text.expect("the status line");
    assert!(text.contains("503"), "{text}");
    assert!(text.contains("Service Unavailable"), "{text}");
}

#[test]
fn a_timeout_without_an_answer_is_unreachable_and_reproducible_under_two_seconds() {
    let server = FakeIntervalsServer::start();
    server.script_timeout();
    let client = IntervalsUpload::new(server.base_url()).with_timeout(Duration::from_millis(250));

    let started = Instant::now();
    let report = client.upload(&upload_request()).expect("a timeout report");
    let elapsed = started.elapsed();

    assert_eq!(report.outcome, UploadOutcome::Unreachable);
    assert_eq!(report.http_status, None);
    assert_eq!(report.remote_id, None);
    assert_eq!(report.retry_after_s, None);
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
fn a_refused_connection_is_unreachable_with_no_http_status() {
    let mut server = FakeIntervalsServer::start();
    let base_url = server.base_url();
    server.refuse_connections();

    let report = IntervalsUpload::new(base_url)
        .upload(&upload_request())
        .expect("a refused connection report");

    assert_eq!(report.outcome, UploadOutcome::Unreachable);
    assert_eq!(report.http_status, None);
    assert_eq!(report.remote_id, None);
    assert_eq!(report.retry_after_s, None);
    let text = report.error_text.expect("the transport reason");
    assert!(!text.is_empty(), "the reason is readable");
    assert!(!text.contains(DUMMY_KEY), "{text}");
    assert_eq!(server.request_count(), 0);
}

#[test]
fn other_4xx_and_an_unexpected_2xx_or_3xx_are_permanent() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(422, r#"{"message":"invalid FIT file"}"#));
    server.script_status(400);
    server.script_status(404);
    server.script_status(409);
    server.script_status(204);
    server.script_status(302);
    let client = uploader(&server);

    let invalid = client.upload(&upload_request()).expect("422 report");
    assert_eq!(invalid.outcome, UploadOutcome::Permanent);
    assert_eq!(invalid.http_status, Some(422));
    assert_eq!(invalid.remote_id, None);
    assert_eq!(invalid.retry_after_s, None);
    let text = invalid.error_text.expect("the status line and message");
    assert!(text.contains("422"), "{text}");
    assert!(text.contains("Unprocessable Entity"), "{text}");
    assert!(text.contains("invalid FIT file"), "{text}");

    for status in [400, 404, 409, 204, 302] {
        let report = client.upload(&upload_request()).expect("status report");
        assert_eq!(
            report.outcome,
            UploadOutcome::Permanent,
            "status {status} must stop retrying this ride"
        );
        assert_eq!(report.http_status, Some(status));
        assert_eq!(report.remote_id, None);
        assert!(report.error_text.is_some(), "status {status} carries text");
    }
}

#[test]
fn the_remote_id_falls_back_to_the_first_created_activity() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(
        201,
        r#"{"icu_athlete_id":"i100001","activities":[{"icu_athlete_id":"i100001","id":"i42"},{"id":"i43"}]}"#,
    ));

    let report = run(&server);

    assert_eq!(report.outcome, UploadOutcome::Uploaded);
    assert_eq!(report.http_status, Some(201));
    assert_eq!(report.remote_id.as_deref(), Some("i42"));
}

#[test]
fn a_201_without_a_remote_id_is_still_uploaded() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(201, r#"{"icu_athlete_id":"i100001"}"#));

    let report = run(&server);

    assert_eq!(report.outcome, UploadOutcome::Uploaded);
    assert_eq!(report.http_status, Some(201));
    assert_eq!(report.remote_id, None);
    assert_eq!(report.error_text, None);
}

#[test]
fn the_base_url_is_normalised_and_a_trailing_slash_still_posts_the_same_path() {
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i1");
    let client = IntervalsUpload::new(format!("{}/", server.base_url()));

    assert_eq!(client.base_url(), server.base_url());
    let report = client.upload(&upload_request()).expect("upload report");
    assert_eq!(report.outcome, UploadOutcome::Uploaded);
    let request = server.last_request().expect("captured");
    assert_eq!(request.path, "/api/v1/athlete/0/activities");
    request.assert_external_id(RIDE_ID);
}

#[test]
fn query_values_are_percent_encoded_for_names_with_special_characters() {
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i1");
    let mut request = upload_request();
    request.fields.name = Some("Sweet spot & 3x10 = 30/30".to_string());
    let report = uploader(&server).upload(&request).expect("upload report");
    assert_eq!(report.outcome, UploadOutcome::Uploaded);
    let captured = server.last_request().expect("captured");
    assert_eq!(
        captured.query_param("name").as_deref(),
        Some("Sweet spot & 3x10 = 30/30")
    );
    captured.assert_external_id(RIDE_ID);
}

#[test]
fn the_key_and_the_authorization_value_never_appear_in_the_report_debug_or_error_text() {
    let server = FakeIntervalsServer::start();
    let echoed = format!(
        r#"{{"message":"bad Authorization: Basic {DUMMY_KEY_BASE64} with API_KEY:{DUMMY_KEY} and {DUMMY_KEY} and {DUMMY_KEY_BASE64}"}}"#
    );
    server.script(FakeAnswer::new(401, echoed));

    let request = upload_request();
    let request_debug = format!("{request:?}");
    assert!(!request_debug.contains(DUMMY_KEY), "{request_debug}");
    assert!(!request_debug.contains(DUMMY_KEY_BASE64), "{request_debug}");

    let report = uploader(&server).upload(&request).expect("the 401 report");
    let text = report
        .error_text
        .clone()
        .expect("the sanitised status line and message");
    let debug = format!("{report:?}");
    for leaked in [DUMMY_KEY, DUMMY_KEY_BASE64] {
        assert!(!text.contains(leaked), "error text leaked: {text}");
        assert!(!debug.contains(leaked), "report debug leaked: {debug}");
    }
    assert!(text.contains("401"), "{text}");
    assert!(
        text.contains("••••"),
        "the redaction marker is in the sanitised text: {text}"
    );
}

#[test]
fn an_empty_base_url_is_a_permanent_port_error_before_any_request() {
    let client = IntervalsUpload::new("   ");
    let error = client
        .upload(&upload_request())
        .expect_err("an empty base URL cannot be attempted");
    assert!(matches!(error, PortError::Unavailable(_)), "{error:?}");
    assert!(error.is_permanent());
    assert!(error.to_string().to_ascii_lowercase().contains("base url"));
}

#[test]
fn the_production_default_base_url_is_intervals_icu_and_the_default_timeout_is_30s() {
    let client = IntervalsUpload::new(sb_adapter_sync::upload::DEFAULT_BASE_URL);
    assert_eq!(client.base_url(), "https://intervals.icu");
    assert_eq!(client.timeout(), Duration::from_secs(30));
    let built = IntervalsUpload::new("http://127.0.0.1:9");
    assert_eq!(built.timeout(), Duration::from_secs(30));
    assert_eq!(built.base_url(), "http://127.0.0.1:9");
    let debug = format!("{built:?}");
    assert!(debug.contains("IntervalsUpload"), "{debug}");
    assert!(debug.contains("http://127.0.0.1:9"), "{debug}");
}

// --- a tiny HTTP-date formatter for the 429 HTTP-date test (IMF-fixdate) ----

fn format_http_date(at: SystemTime) -> String {
    let seconds = at
        .duration_since(UNIX_EPOCH)
        .expect("after the epoch")
        .as_secs() as i64;
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = rest / 3600;
    let minute = (rest % 3600) / 60;
    let second = rest % 60;
    let weekdays = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    let months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let weekday = weekdays[((days + 4).rem_euclid(7)) as usize];
    format!(
        "{weekday}, {day:02} {} {year:04} {hour:02}:{minute:02}:{second:02} GMT",
        months[(month - 1) as usize]
    )
}

/// BE-80: the Intervals.icu client is the `intervals` destination's adapter far
/// only — a request for the Strava destination is refused before any request
/// (the shell wires one `UploadPort` per destination, `SyncUploads`, and never
/// crosses them).
#[test]
fn the_intervals_client_refuses_every_strava_destination_request_before_a_socket_send() {
    let server = FakeIntervalsServer::start();
    let client = uploader(&server);

    let mut request = upload_request();
    request.destination = SyncDestination::Strava;
    let err = client.upload(&request).expect_err("upload refuses strava");
    assert!(matches!(err, PortError::Unavailable(_)), "got {err:?}");

    let err = client
        .fetch_activity(&ActivityRequest {
            destination: SyncDestination::Strava,
            remote_id: "2847193642".to_string(),
            api_key: Secret::new(DUMMY_KEY),
        })
        .expect_err("the activity read refuses strava");
    assert!(matches!(err, PortError::RemoteRead(_)), "got {err:?}");

    let err = client
        .probe_credential(&CredentialProbeRequest {
            destination: SyncDestination::Strava,
            api_key: Secret::new(DUMMY_KEY),
        })
        .expect_err("the credential probe refuses strava");
    assert!(matches!(err, PortError::Unavailable(_)), "got {err:?}");

    assert_eq!(
        server.request_count(),
        0,
        "no request is sent for a foreign destination"
    );
}

#[test]
fn the_mapped_description_is_a_query_parameter_and_an_opted_out_field_is_absent() {
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i1");
    let mut request = upload_request();
    request.fields = sb_ports::UploadFields {
        name: Some(ACTIVITY_NAME.to_string()),
        description: Some("Sweet spot · 45 min".to_string()),
        private: Some(true),
        sport_type: Some("Ride".to_string()),
    };
    let report = uploader(&server).upload(&request).expect("upload report");
    assert_eq!(report.outcome, UploadOutcome::Uploaded);
    let captured = server.last_request().expect("captured");
    assert_eq!(captured.query_param("name").as_deref(), Some(ACTIVITY_NAME));
    assert_eq!(
        captured.query_param("description").as_deref(),
        Some("Sweet spot · 45 min"),
        "the mapped description travels as the documented description query parameter"
    );
    captured.assert_external_id(RIDE_ID);

    // Opting a field out removes the query parameter: the request carries no
    // `name`, no `description` and the external_id alone.
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i1");
    let mut request = upload_request();
    request.fields = sb_ports::UploadFields {
        name: None,
        description: None,
        private: None,
        sport_type: None,
    };
    let report = uploader(&server).upload(&request).expect("upload report");
    assert_eq!(report.outcome, UploadOutcome::Uploaded);
    let captured = server.last_request().expect("captured");
    assert_eq!(captured.query_param("name"), None);
    assert_eq!(captured.query_param("description"), None);
    captured.assert_external_id(RIDE_ID);
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}
