//! BE-84 (SYNC-15, NFR-45, order 49 of the v0.4 plan) — the Intervals.icu
//! athlete-value read and the confirmed-FTP push over the local fake server.
//!
//! Every test points [`IntervalsUpload`] at a `sb_testkit::FakeIntervalsServer`
//! bound to `127.0.0.1:0`; no test opens a non-loopback socket. No assertion
//! message prints the dummy key or the `Authorization` header (§2.3 item 12).

use std::time::{Duration, Instant};

use sb_adapter_sync::IntervalsUpload;
use sb_ports::{
    AthleteFtpPushOutcome, AthleteFtpPushRequest, AthleteValuePort, AthleteValueReadOutcome,
    AthleteValueRequest, PortError, Secret, SyncDestination,
};
use sb_testkit::{FakeAnswer, FakeIntervalsServer};

/// The obvious dummy of §2.3 item 12 — never a real key.
const DUMMY_KEY: &str = "test-key-not-real";
/// `base64("API_KEY:test-key-not-real")` — the credential form a test plants
/// in a response body to prove the redaction.
const DUMMY_KEY_BASE64: &str = "QVBJX0tFWTp0ZXN0LWtleS1ub3QtcmVhbA==";
/// `2026-12-25T08:30:00.000Z` in epoch milliseconds.
const UPDATED_MS: i64 = 1_798_187_400_000;
/// The boundaries the fake destination exposes for the ride settings.
const ZONES: [u32; 5] = [150, 200, 240, 280, 320];

fn read_request() -> AthleteValueRequest {
    AthleteValueRequest {
        destination: SyncDestination::Intervals,
        api_key: Secret::new(DUMMY_KEY),
    }
}

fn push_request(ftp_w: u16) -> AthleteFtpPushRequest {
    AthleteFtpPushRequest {
        destination: SyncDestination::Intervals,
        ftp_w: sb_domain::Watt::new(ftp_w).unwrap(),
        api_key: Secret::new(DUMMY_KEY),
    }
}

fn client(server: &FakeIntervalsServer) -> IntervalsUpload {
    IntervalsUpload::new(server.base_url())
}

#[test]
fn a_read_answers_the_ftp_the_zone_boundaries_and_the_updated_instant() {
    let server = FakeIntervalsServer::start();
    server.script_athlete(248, "2026-12-25T08:30:00.000Z", &ZONES);

    let read = client(&server)
        .read_athlete_value(&read_request())
        .expect("an HTTP answer is a read report, not a port error");

    assert_eq!(read.outcome, AthleteValueReadOutcome::Ok);
    assert_eq!(read.outcome.word(), "ok");
    assert_eq!(read.http_status, Some(200));
    assert_eq!(read.error_text, None);
    let value = read.value.expect("the ride entry carries an FTP");
    assert_eq!(value.ftp_w, sb_domain::Watt::new(248).unwrap());
    assert_eq!(
        value.power_zones, ZONES,
        "the exposed zone boundaries are read, not derived"
    );
    assert_eq!(value.updated_at_ms, Some(UPDATED_MS));

    assert_eq!(server.request_count(), 1);
    let request = server.last_request().expect("the read was captured");
    assert_eq!(request.method, "GET");
    assert_eq!(
        request.path, "/api/v1/athlete/0",
        "the documented athlete read, athlete id 0"
    );
    assert!(request.body().is_empty(), "a read sends no body");
    request.assert_basic_auth(DUMMY_KEY);
}

#[test]
fn an_athlete_answer_without_ride_settings_is_ok_with_no_value() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(
        200,
        r#"{"id":"i100001","sportSettings":[{"id":1,"types":["Run"],"ftp":0}]}"#,
    ));

    let read = client(&server)
        .read_athlete_value(&read_request())
        .expect("an answer without ride settings is still a read report");

    assert_eq!(read.outcome, AthleteValueReadOutcome::Ok);
    assert_eq!(read.http_status, Some(200));
    assert_eq!(
        read.value, None,
        "nothing the destination exposes is invented"
    );
}

#[test]
fn a_zero_ftp_is_no_value_a_proposal_could_carry() {
    let server = FakeIntervalsServer::start();
    server.script_athlete(0, "2026-12-25T08:30:00.000Z", &[]);

    let read = client(&server)
        .read_athlete_value(&read_request())
        .expect("the read report");

    assert_eq!(read.outcome, AthleteValueReadOutcome::Ok);
    assert_eq!(read.value, None, "a zero FTP is no reading");
}

#[test]
fn a_401_and_a_403_are_auth_rejected_and_never_echo_the_key() {
    for status in [401u16, 403u16] {
        let server = FakeIntervalsServer::start();
        server.script(FakeAnswer::new(
            status,
            format!(
                r#"{{"error":"bad key","echo":"Authorization: Basic {DUMMY_KEY_BASE64}","pair":"API_KEY:{DUMMY_KEY}"}}"#
            ),
        ));

        let read = client(&server)
            .read_athlete_value(&read_request())
            .expect("a refusal is a read report");

        assert_eq!(read.outcome, AthleteValueReadOutcome::AuthRejected);
        assert_eq!(read.outcome.word(), "authRejected");
        assert_eq!(read.http_status, Some(status));
        assert_eq!(read.value, None);
        let text = read.error_text.expect("the refusal reason");
        assert!(text.starts_with(&format!("{status} ")), "{text}");
        assert!(text.contains("bad key"), "{text}");
        assert!(!text.contains(DUMMY_KEY), "{text}");
        assert!(!text.contains(DUMMY_KEY_BASE64), "{text}");
    }
}

#[test]
fn another_status_is_failed_and_keeps_the_key_out_of_the_text() {
    for status in [404u16, 500u16] {
        let server = FakeIntervalsServer::start();
        server.script(FakeAnswer::new(
            status,
            format!(r#"{{"error":"nope","key":"{DUMMY_KEY}"}}"#),
        ));

        let read = client(&server)
            .read_athlete_value(&read_request())
            .expect("any status is a read report");

        assert_eq!(read.outcome, AthleteValueReadOutcome::Failed);
        assert_eq!(read.http_status, Some(status));
        assert_eq!(read.value, None);
        let text = read.error_text.expect("the failure reason");
        assert!(!text.contains(DUMMY_KEY), "{text}");
    }
}

#[test]
fn a_refused_connection_and_a_timeout_are_failed_with_no_http_status() {
    let mut server = FakeIntervalsServer::start();
    let base_url = server.base_url();
    server.refuse_connections();
    let read = IntervalsUpload::new(base_url)
        .read_athlete_value(&read_request())
        .expect("a refused connection is a read report");
    assert_eq!(read.outcome, AthleteValueReadOutcome::Failed);
    assert_eq!(read.http_status, None);
    assert_eq!(read.value, None);
    assert!(!read.error_text.expect("the reason").contains(DUMMY_KEY));

    let server = FakeIntervalsServer::start();
    server.script_timeout();
    let client = IntervalsUpload::new(server.base_url()).with_timeout(Duration::from_millis(250));
    let started = Instant::now();
    let read = client
        .read_athlete_value(&read_request())
        .expect("a timeout report");
    let elapsed = started.elapsed();
    assert_eq!(read.outcome, AthleteValueReadOutcome::Failed);
    assert_eq!(read.http_status, None);
    assert!(elapsed < Duration::from_secs(2), "{elapsed:?}");
    server.stop();
}

#[test]
fn a_read_for_another_destination_or_without_a_base_url_cannot_be_attempted() {
    let client = IntervalsUpload::new("   ");
    let error = client
        .read_athlete_value(&read_request())
        .expect_err("no request without a base URL");
    assert!(matches!(error, PortError::Unavailable(_)), "{error}");
    let error = client
        .push_athlete_ftp(&push_request(250))
        .expect_err("no push without a base URL");
    assert!(matches!(error, PortError::Unavailable(_)), "{error}");

    let client = IntervalsUpload::new("http://127.0.0.1:1");
    let error = client
        .read_athlete_value(&AthleteValueRequest {
            destination: SyncDestination::Strava,
            api_key: Secret::new(DUMMY_KEY),
        })
        .expect_err("the Intervals client serves the intervals destination only");
    assert!(matches!(error, PortError::Unavailable(_)), "{error}");
    let error = client
        .push_athlete_ftp(&AthleteFtpPushRequest {
            destination: SyncDestination::Garmin,
            ftp_w: sb_domain::Watt::new(250).unwrap(),
            api_key: Secret::new(DUMMY_KEY),
        })
        .expect_err("the Intervals client serves the intervals destination only");
    assert!(matches!(error, PortError::Unavailable(_)), "{error}");
}

#[test]
fn a_push_reads_the_ride_settings_then_puts_the_same_object_with_only_the_ftp_replaced() {
    let server = FakeIntervalsServer::start();
    server.script_athlete(248, "2026-12-25T08:30:00.000Z", &ZONES);
    server.script_sport_settings(265, "2026-12-26T08:00:00.000Z", &ZONES);

    let report = client(&server)
        .push_athlete_ftp(&push_request(265))
        .expect("an HTTP answer is a push report");

    assert_eq!(report.outcome, AthleteFtpPushOutcome::Pushed);
    assert_eq!(report.outcome.word(), "pushed");
    assert_eq!(report.http_status, Some(200));
    assert_eq!(report.error_text, None);

    assert_eq!(server.request_count(), 2, "a read then one PUT");
    let requests = server.requests();
    assert_eq!(requests[0].method, "GET");
    assert_eq!(requests[0].path, "/api/v1/athlete/0");
    let put = &requests[1];
    assert_eq!(put.method, "PUT");
    assert_eq!(
        put.path, "/api/v1/athlete/0/sport-settings/Ride",
        "the documented updateSettings path with the activity type as the id"
    );
    assert_eq!(
        put.query_param("recalcHrZones").as_deref(),
        Some("false"),
        "an FTP push never asks the destination to recompute heart-rate zones"
    );
    assert_eq!(
        put.header("content-type"),
        Some("application/json"),
        "the documented SportSettings request body is JSON"
    );
    put.assert_basic_auth(DUMMY_KEY);

    let body = String::from_utf8(put.body().to_vec()).expect("the body is text");
    assert!(body.contains("\"ftp\":265"), "{body}");
    assert!(
        !body.contains("\"ftp\":248"),
        "the old value is gone: {body}"
    );
    assert!(
        body.contains("\"indoor_ftp\":240"),
        "every other field goes back as the destination sent it: {body}"
    );
    assert!(
        body.contains("\"power_zones\":[150, 200, 240, 280, 320]"),
        "{body}"
    );
    assert!(
        body.contains("\"types\":[\"Ride\",\"MountainBikeRide\"]"),
        "{body}"
    );
    assert!(body.contains("\"id\":2"), "{body}");
    assert!(
        !body.contains("\"Run\""),
        "the run settings entry is never sent: {body}"
    );
}

#[test]
fn a_push_refused_with_401_or_403_is_auth_rejected_and_the_key_stays_out() {
    for status in [401u16, 403u16] {
        let server = FakeIntervalsServer::start();
        server.script_athlete(248, "2026-12-25T08:30:00.000Z", &ZONES);
        server.script(FakeAnswer::new(
            status,
            format!(r#"{{"error":"denied","key":"{DUMMY_KEY}"}}"#),
        ));

        let report = client(&server)
            .push_athlete_ftp(&push_request(265))
            .expect("a refusal is a push report");

        assert_eq!(report.outcome, AthleteFtpPushOutcome::AuthRejected);
        assert_eq!(report.http_status, Some(status));
        let text = report.error_text.expect("the refusal reason");
        assert!(text.starts_with(&format!("{status} ")), "{text}");
        assert!(!text.contains(DUMMY_KEY), "{text}");
    }
}

#[test]
fn a_push_whose_settings_read_is_refused_never_sends_the_put() {
    let server = FakeIntervalsServer::start();
    server.script_status(401);

    let report = client(&server)
        .push_athlete_ftp(&push_request(265))
        .expect("the read's refusal is a push report");

    assert_eq!(report.outcome, AthleteFtpPushOutcome::AuthRejected);
    assert_eq!(report.http_status, Some(401));
    assert_eq!(
        server.request_count(),
        1,
        "the Put is never sent when the settings could not be read"
    );
}

#[test]
fn a_push_without_ride_settings_in_the_answer_is_failed_and_sends_no_put() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(
        200,
        r#"{"id":"i100001","sportSettings":[]}"#,
    ));

    let report = client(&server)
        .push_athlete_ftp(&push_request(265))
        .expect("a push report");

    assert_eq!(report.outcome, AthleteFtpPushOutcome::Failed);
    assert_eq!(report.http_status, None);
    assert_eq!(server.request_count(), 1, "no ride settings, no PUT");
    let text = report.error_text.expect("the reason");
    assert!(text.contains("ride sport settings"), "{text}");
    assert!(!text.contains(DUMMY_KEY), "{text}");
}

#[test]
fn a_push_answered_with_another_status_or_a_refused_connection_is_failed() {
    let server = FakeIntervalsServer::start();
    server.script_athlete(248, "2026-12-25T08:30:00.000Z", &ZONES);
    server.script(FakeAnswer::new(422, r#"{"error":"bad ftp"}"#));
    let report = client(&server)
        .push_athlete_ftp(&push_request(265))
        .expect("a push report");
    assert_eq!(report.outcome, AthleteFtpPushOutcome::Failed);
    assert_eq!(report.http_status, Some(422));
    assert!(report.error_text.expect("the reason").contains("bad ftp"));

    let mut server = FakeIntervalsServer::start();
    let base_url = server.base_url();
    server.refuse_connections();
    let report = IntervalsUpload::new(base_url)
        .push_athlete_ftp(&push_request(265))
        .expect("a push report");
    assert_eq!(report.outcome, AthleteFtpPushOutcome::Failed);
    assert_eq!(report.http_status, None);
    assert!(!report.error_text.expect("the reason").contains(DUMMY_KEY));
}

#[test]
fn the_sport_settings_path_of_a_push_is_the_documented_one() {
    assert_eq!(
        sb_adapter_sync::athlete::SPORT_SETTINGS_PATH,
        "/api/v1/athlete/0/sport-settings"
    );
    assert_eq!(sb_adapter_sync::athlete::RIDE_SPORT_TYPE, "Ride");
    assert_eq!(
        sb_adapter_sync::athlete::RECALC_HR_ZONES_QUERY,
        ("recalcHrZones", "false")
    );
    assert_eq!(sb_adapter_sync::upload::ATHLETE_PATH, "/api/v1/athlete/0");
}

#[test]
fn a_push_for_another_destination_or_without_a_base_url_cannot_be_attempted() {
    let stranger = AthleteFtpPushRequest {
        destination: SyncDestination::Strava,
        ftp_w: sb_domain::Watt::new(265).unwrap(),
        api_key: Secret::new(DUMMY_KEY),
    };
    let refused = IntervalsUpload::new("http://127.0.0.1:1")
        .push_athlete_ftp(&stranger)
        .expect_err("the Intervals.icu client pushes the intervals destination only");
    assert!(matches!(refused, PortError::Unavailable(_)), "{refused:?}");
    assert!(!refused.to_string().contains(DUMMY_KEY), "{refused}");

    let refused = IntervalsUpload::new("")
        .push_athlete_ftp(&push_request(265))
        .expect_err("an empty base URL cannot push");
    assert!(matches!(refused, PortError::Unavailable(_)), "{refused:?}");
    assert!(!refused.to_string().contains(DUMMY_KEY), "{refused}");
}

#[test]
fn a_read_of_another_destination_is_refused_and_the_key_stays_out_of_the_error() {
    let stranger = AthleteValueRequest {
        destination: SyncDestination::Garmin,
        api_key: Secret::new(DUMMY_KEY),
    };
    let refused = IntervalsUpload::new("http://127.0.0.1:1")
        .read_athlete_value(&stranger)
        .expect_err("the Intervals.icu client reads the intervals destination only");
    assert!(matches!(refused, PortError::Unavailable(_)), "{refused:?}");
    assert!(!refused.to_string().contains(DUMMY_KEY), "{refused}");
}

#[test]
fn a_push_whose_settings_answer_is_not_json_is_failed_and_sends_no_put() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(200, "not json at all"));

    let report = client(&server)
        .push_athlete_ftp(&push_request(265))
        .expect("a push report");

    assert_eq!(report.outcome, AthleteFtpPushOutcome::Failed);
    assert_eq!(report.http_status, None);
    assert_eq!(server.request_count(), 1, "no ride settings, no PUT");
    let text = report.error_text.expect("the reason");
    assert!(text.contains("ride sport settings"), "{text}");
    assert!(!text.contains(DUMMY_KEY), "{text}");
}
