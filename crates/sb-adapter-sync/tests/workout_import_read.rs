//! BE-86 (SYNC-17, order 52 of the v0.4 plan) — the Intervals.icu
//! structured-workout read over the local fake server.
//!
//! Every test points [`IntervalsUpload`] at a `sb_testkit::FakeIntervalsServer`
//! bound to `127.0.0.1:0`; no test opens a non-loopback socket. No assertion
//! message prints the dummy key or the `Authorization` header (§2.3 item 12).

use std::time::Duration;

use sb_adapter_sync::IntervalsUpload;
use sb_ports::{
    PortError, Secret, SyncDestination, WorkoutImportRequest, WorkoutImportSourcePort,
    WorkoutReadOutcome,
};
use sb_testkit::{FakeAnswer, FakeIntervalsServer};

/// The obvious dummy of §2.3 item 12 — never a real key.
const DUMMY_KEY: &str = "test-key-not-real";

fn request() -> WorkoutImportRequest {
    WorkoutImportRequest {
        destination: SyncDestination::Intervals,
        oldest: "2000-01-01".to_string(),
        newest: "2099-12-31".to_string(),
        api_key: Secret::new(DUMMY_KEY),
    }
}

fn client(server: &FakeIntervalsServer) -> IntervalsUpload {
    IntervalsUpload::new(server.base_url())
}

const EVENTS: &str = r#"[
    { "id": 46696127, "start_date_local": "2026-12-28T07:00:00", "type": "Ride",
      "category": "WORKOUT", "name": "Big Gear Grinds",
      "workout_doc": { "steps": [
          { "text": "Warm up", "duration": 300, "warmup": true, "ramp": true,
            "power": { "start": 50.0, "end": 70.0, "units": "%ftp" } },
          { "reps": 4, "steps": [
              { "text": "Work", "duration": 480, "power": { "value": 100.0, "units": "%ftp" },
                "cadence": { "value": 95.0, "units": "rpm" } },
              { "text": "Recovery", "duration": 240, "power": { "value": 55.0, "units": "%ftp" } } ] }
      ] } }
]"#;

#[test]
fn the_documented_events_read_answers_the_domains_workouts() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(200, EVENTS));

    let report = client(&server)
        .read_structured_workouts(&request())
        .expect("an HTTP answer is a report, not a port error");

    assert_eq!(report.outcome, WorkoutReadOutcome::Read);
    assert_eq!(report.outcome.word(), "read");
    assert_eq!(report.http_status, Some(200));
    assert_eq!(report.error_text, None);
    assert_eq!(report.workouts.len(), 1);
    let workout = &report.workouts[0];
    assert_eq!(workout.source_workout_id, "46696127");
    assert_eq!(workout.name, "Big Gear Grinds");
    assert_eq!(workout.steps.len(), 2);
    // The converted template is the native model (BE-85).
    let template = sb_domain::convert_imported_workout(workout).expect("it converts");
    assert_eq!(template.id.as_str(), "import-intervals-46696127");

    assert_eq!(server.request_count(), 1);
    let request = server.last_request().expect("the read was captured");
    assert_eq!(
        request.method, "GET",
        "read-only: the import issues GET only"
    );
    assert_eq!(request.path, "/api/v1/athlete/0/events");
    assert!(
        request.query.contains("category=WORKOUT"),
        "the planned-workout category is asked for"
    );
    assert!(request.query.contains("oldest=2000-01-01"));
    assert!(request.query.contains("newest=2099-12-31"));
    assert!(
        !request.query.contains("resolve"),
        "resolve=true would convert % FTP into watts"
    );
    assert!(request.body().is_empty(), "a read sends no body");
    request.assert_basic_auth(DUMMY_KEY);
}

#[test]
fn an_empty_calendar_is_an_empty_batch() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(200, "[]"));
    let report = client(&server)
        .read_structured_workouts(&request())
        .unwrap();
    assert_eq!(report.outcome, WorkoutReadOutcome::Read);
    assert!(report.workouts.is_empty());
}

#[test]
fn a_refused_credential_is_an_auth_rejected_report_without_the_key() {
    let server = FakeIntervalsServer::start();
    // The answer echoes the credential back: the adapter must strip it.
    server.script(FakeAnswer::new(
        401,
        format!("{{\"message\":\"bad key {DUMMY_KEY} (API_KEY:{DUMMY_KEY})\"}}"),
    ));
    let report = client(&server)
        .read_structured_workouts(&request())
        .unwrap();
    assert_eq!(report.outcome, WorkoutReadOutcome::AuthRejected);
    assert_eq!(report.http_status, Some(401));
    assert!(report.workouts.is_empty());
    let reason = report.error_text.expect("the redacted reason");
    assert!(
        !reason.contains(DUMMY_KEY),
        "the key is stripped from the reason"
    );
}

#[test]
fn a_rate_limit_carries_the_wait_and_a_server_error_is_a_failure() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::status(429).with_header("Retry-After", "90"));
    let limited = client(&server)
        .read_structured_workouts(&request())
        .unwrap();
    assert_eq!(limited.outcome, WorkoutReadOutcome::RateLimited);
    assert_eq!(limited.retry_after_s, Some(90));
    assert!(limited.workouts.is_empty());

    server.script(FakeAnswer::status(503));
    let failed = client(&server)
        .read_structured_workouts(&request())
        .unwrap();
    assert_eq!(failed.outcome, WorkoutReadOutcome::Failed);
    assert_eq!(failed.http_status, Some(503));
    assert!(failed.workouts.is_empty());
    assert!(failed.error_text.is_some());
}

#[test]
fn an_answer_that_is_not_the_events_array_fails_the_read_and_returns_no_workout() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(200, "{\"error\":\"not an events array\"}"));
    let report = client(&server)
        .read_structured_workouts(&request())
        .unwrap();
    assert_eq!(report.outcome, WorkoutReadOutcome::Failed);
    assert!(
        report.workouts.is_empty(),
        "a malformed answer must never look like an empty calendar"
    );
    assert!(report.error_text.is_some());
}

#[test]
fn a_read_on_another_destination_or_an_empty_base_url_is_unavailable() {
    let server = FakeIntervalsServer::start();
    let mut other = request();
    other.destination = SyncDestination::Garmin;
    assert!(matches!(
        client(&server).read_structured_workouts(&other),
        Err(PortError::Unavailable(_))
    ));
    let empty = IntervalsUpload::new("");
    assert!(matches!(
        empty.read_structured_workouts(&request()),
        Err(PortError::Unavailable(_))
    ));
    assert_eq!(server.request_count(), 0);
}

#[test]
fn a_transport_failure_is_a_failed_report_with_the_key_stripped_from_its_reason() {
    let server = FakeIntervalsServer::start();
    server.script_timeout();
    let client = IntervalsUpload::new(server.base_url()).with_timeout(Duration::from_millis(60));
    let report = client
        .read_structured_workouts(&request())
        .expect("a transport failure is a report, not a port error");
    assert_eq!(report.outcome, WorkoutReadOutcome::Failed);
    assert_eq!(report.http_status, None);
    assert!(report.workouts.is_empty());
    let reason = report.error_text.expect("the redacted reason");
    assert!(
        !reason.contains(DUMMY_KEY),
        "the key is stripped from the failure"
    );
}
