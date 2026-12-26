//! BE-83 — the Garmin Connect client behind `ImportSourcePort` (SYNC-10) over
//! the local fake server: the API key is exchanged for a bearer token, the
//! listing is read and filtered to the `since` instant, the original FIT file
//! (a ZIP) and the JSON details stream parse into the domain's one
//! `ImportedActivity` with the source's own timestamps and no resampling, a
//! malformed activity is `Unparsable`, the credential never reaches an error
//! text and the wrong destination is refused. No test opens a non-loopback
//! socket (D-V4-17).

use std::time::Duration;

use sb_adapter_sync::garmin::{DEFAULT_BASE_URL, GarminConnect, parse_gmt_timestamp, utc_date};
use sb_domain::{ImportFormat, ImportedActivity, Metric};
use sb_ports::{
    ImportActivityOutcome, ImportActivityRequest, ImportListOutcome, ImportListRequest,
    ImportSourcePort, Secret, SyncDestination,
};
use sb_testkit::{
    FakeAnswer, FakeIntervalsServer, GARMIN_FIXTURE_START_EPOCH_MS, GARMIN_FIXTURE_START_TIME_GMT,
    garmin_activity_details_body, garmin_activity_list_body, garmin_activity_summary,
    garmin_fixture_rows, garmin_token_body,
};

/// The dummy API key of the tests: not a credential, and never a value any
/// report, audit row or failure message may carry.
const DUMMY_KEY: &str = "garmin-test-key-not-real";
const DEVICE_ID: &str = "3354680353";

fn client(server: &FakeIntervalsServer) -> GarminConnect {
    GarminConnect::new(server.base_url()).with_timeout(Duration::from_millis(400))
}

fn list_request(since: Option<i64>) -> ImportListRequest {
    ImportListRequest {
        destination: SyncDestination::Garmin,
        since_epoch_ms: since,
        api_key: Secret::new(DUMMY_KEY),
    }
}

fn fetch_request(activity_id: &str, format: ImportFormat) -> ImportActivityRequest {
    ImportActivityRequest {
        destination: SyncDestination::Garmin,
        activity_id: activity_id.to_string(),
        started_at_epoch_ms: GARMIN_FIXTURE_START_EPOCH_MS,
        device: sb_domain::RideDevice::new(
            sb_domain::DeviceId::new(format!("garmin-{DEVICE_ID}")),
            "Garmin",
            Vec::<sb_domain::DeviceRole>::new(),
        ),
        format,
        api_key: Secret::new(DUMMY_KEY),
    }
}

fn fixture_list() -> String {
    garmin_activity_list_body(&[
        garmin_activity_summary(
            "1234567890",
            GARMIN_FIXTURE_START_EPOCH_MS,
            GARMIN_FIXTURE_START_TIME_GMT,
            DEVICE_ID,
            "Endurance ride",
        ),
        garmin_activity_summary(
            "1234567891",
            GARMIN_FIXTURE_START_EPOCH_MS + 3_600_000,
            "2025-12-29 10:20:00",
            DEVICE_ID,
            "Second ride",
        ),
    ])
}

#[test]
fn the_production_base_url_is_the_personal_api_host() {
    assert_eq!(DEFAULT_BASE_URL, "https://personal.connectapi.garmin.com");
    let local = GarminConnect::new("http://127.0.0.1:9");
    assert_eq!(local.base_url(), "http://127.0.0.1:9");
    let printed = format!("{local:?}");
    assert!(printed.contains("127.0.0.1:9"), "{printed}");
    assert!(!printed.contains(DUMMY_KEY), "the client holds no key");
}

#[test]
fn the_listing_exchanges_the_key_for_a_bearer_token_and_reads_the_activities() {
    let server = FakeIntervalsServer::start();
    server.script_garmin_token();
    server.script_garmin_activity_list(fixture_list());

    let report = client(&server)
        .list_activities(&list_request(None))
        .expect("the listing answers a report");
    assert_eq!(report.outcome, ImportListOutcome::Listed);
    assert_eq!(report.http_status, Some(200));
    assert_eq!(report.activities.len(), 2, "both activities are listed");
    let first = &report.activities[0];
    assert_eq!(first.activity_id, "1234567890");
    assert_eq!(first.started_at_epoch_ms, GARMIN_FIXTURE_START_EPOCH_MS);
    assert_eq!(first.device.device.as_str(), format!("garmin-{DEVICE_ID}"));
    assert_eq!(
        first.formats,
        vec![ImportFormat::Fit, ImportFormat::Json],
        "FIT first (the original file), JSON second"
    );
    assert_eq!(report.activities[1].activity_id, "1234567891");
    assert_eq!(
        report.activities[1].started_at_epoch_ms,
        GARMIN_FIXTURE_START_EPOCH_MS + 3_600_000
    );

    let requests = server.requests();
    assert_eq!(requests.len(), 2, "one token exchange and one list call");
    assert_eq!(requests[0].method, "POST");
    assert_eq!(
        requests[0].path,
        "/personalapitoken-service/personal-api/personal-api-key/token"
    );
    assert_eq!(
        requests[0].header("authorization"),
        Some(format!("ApiKey {DUMMY_KEY}").as_str()),
        "the key is the ApiKey header of the token exchange"
    );
    assert_eq!(requests[1].method, "GET");
    assert_eq!(
        requests[1].path,
        "/activitylist-service/activities/search/activities"
    );
    assert_eq!(
        requests[1].header("authorization"),
        Some("Bearer fake-garmin-access-token-not-real"),
        "the data call carries the exchanged token, never the key"
    );
    assert_eq!(requests[1].query_param("start").as_deref(), Some("0"));
    assert_eq!(requests[1].query_param("limit").as_deref(), Some("100"));
    assert_eq!(
        requests[1].query_param("startDate"),
        None,
        "the very first run lists from the beginning"
    );
    assert!(
        !format!("{:?}", report).contains(DUMMY_KEY),
        "the report never carries the key"
    );
}

#[test]
fn a_since_instant_sends_the_date_filter_and_filters_the_listing_to_it() {
    let server = FakeIntervalsServer::start();
    server.script_garmin_token();
    server.script_garmin_activity_list(fixture_list());
    let since = GARMIN_FIXTURE_START_EPOCH_MS + 1;

    let report = client(&server)
        .list_activities(&list_request(Some(since)))
        .expect("the listing answers a report");
    assert_eq!(report.outcome, ImportListOutcome::Listed);
    assert_eq!(
        report.activities.len(),
        1,
        "the activity before the watermark is filtered out client-side"
    );
    assert_eq!(report.activities[0].activity_id, "1234567891");
    let request = server.last_request().expect("the list call is captured");
    assert_eq!(
        request.query_param("startDate").as_deref(),
        Some("2025-12-29"),
        "the endpoint filters by date; the exact instant is the client's filter"
    );
}

#[test]
fn the_fit_file_is_unzipped_and_converted_at_the_sources_own_timestamps() {
    let server = FakeIntervalsServer::start();
    server.script_garmin_token();
    server.script_garmin_activity_file_zip();

    let report = client(&server)
        .fetch_activity(&fetch_request("1234567890", ImportFormat::Fit))
        .expect("the fetch answers a report");
    assert_eq!(report.outcome, ImportActivityOutcome::Imported);
    let activity = report.activity.expect("the parsed activity");
    assert_eq!(activity.provenance.source.word(), "garmin");
    assert_eq!(activity.provenance.activity_id, "1234567890");
    assert_eq!(activity.provenance.format, ImportFormat::Fit);
    assert_eq!(
        activity.started_at_epoch_ms,
        GARMIN_FIXTURE_START_EPOCH_MS as u64
    );

    // No resampling: four samples at the source's own timestamps, the 4-second
    // hole between 2 000 and 6 000 ms intact and marked as one gap.
    let offsets: Vec<i64> = activity.samples.iter().map(|s| s.at.as_millis()).collect();
    assert_eq!(offsets, vec![0, 1_000, 2_000, 6_000]);
    let seqs: Vec<u64> = activity.samples.iter().map(|s| s.seq).collect();
    assert_eq!(seqs, vec![1, 2, 3, 4]);
    assert_eq!(activity.gaps.len(), 1, "the hole is one gap mark");
    let gap = &activity.gaps[0];
    assert_eq!(gap.start.as_millis(), 2_000);
    assert_eq!(gap.end.as_millis(), 6_000);
    assert_eq!(gap.missed_count(), 3, "three 1 Hz samples are missing");

    // The values as the FIT file carries them; nothing invented for a metric
    // the record does not carry.
    let powers: Vec<Option<u16>> = activity
        .samples
        .iter()
        .map(|s| s.power.map(|w| w.value()))
        .collect();
    assert_eq!(powers, vec![Some(180), Some(185), Some(190), Some(195)]);
    assert_eq!(activity.samples[2].heart_rate_bpm, None);
    assert_eq!(activity.samples[0].heart_rate_bpm, Some(132));
    assert_eq!(activity.samples[3].heart_rate_bpm, Some(141));
    assert_eq!(activity.samples[0].cadence_rpm, Some(88));
    let speeds: Vec<Option<u16>> = activity.samples.iter().map(|s| s.speed_kmh).collect();
    assert_eq!(speeds, vec![Some(24), Some(25), Some(26), Some(27)]);

    // The device identity: the listing's id and the FIT's own product name.
    assert_eq!(activity.devices.len(), 1);
    assert_eq!(
        activity.devices[0].device.as_str(),
        format!("garmin-{DEVICE_ID}")
    );
    assert_eq!(activity.devices[0].name, "Edge 830");
    assert!(
        activity.devices[0]
            .roles
            .contains(&sb_domain::DeviceRole::Power),
        "the roles follow the metrics the stream carries"
    );

    // One source for the whole activity: the head unit under its strongest
    // metric (power), so the gap rule tracked one stream.
    for sample in &activity.samples {
        assert_eq!(sample.source.metric, Metric::Power);
        assert_eq!(sample.source.device.as_str(), format!("garmin-{DEVICE_ID}"));
    }

    let request = server.last_request().expect("the file call is captured");
    assert_eq!(request.method, "GET");
    assert_eq!(request.path, "/download-service/files/activity/1234567890");
    assert_eq!(
        request.header("accept"),
        Some("*/*"),
        "the file endpoint answers 406 to application/json"
    );
    assert_eq!(
        request.header("authorization"),
        Some("Bearer fake-garmin-access-token-not-real")
    );
}

#[test]
fn the_json_details_stream_converts_to_the_same_samples_as_the_fit_file() {
    let rows = garmin_fixture_rows();
    let body = garmin_activity_details_body(GARMIN_FIXTURE_START_EPOCH_MS, &rows);
    let server = FakeIntervalsServer::start();
    server.script_garmin_token();
    server.script_garmin_activity_details(body);

    let report = client(&server)
        .fetch_activity(&fetch_request("1234567890", ImportFormat::Json))
        .expect("the fetch answers a report");
    assert_eq!(report.outcome, ImportActivityOutcome::Imported);
    let json_activity = report.activity.expect("the parsed activity");
    assert_eq!(json_activity.provenance.format, ImportFormat::Json);
    assert_eq!(
        json_activity.samples.len(),
        4,
        "one sample per details row, nothing dropped"
    );
    let offsets: Vec<i64> = json_activity
        .samples
        .iter()
        .map(|s| s.at.as_millis())
        .collect();
    assert_eq!(offsets, vec![0, 1_000, 2_000, 6_000]);
    assert_eq!(json_activity.gaps.len(), 1, "the same hole is one gap");

    let request = server.last_request().expect("the details call is captured");
    assert_eq!(
        request.path,
        "/activity-service/activity/1234567890/details"
    );

    // The FIT file of the same recording: the samples and the device must not
    // differ between the two wire formats (the seed of a cross-format dedupe).
    let fit_server = FakeIntervalsServer::start();
    fit_server.script_garmin_token();
    fit_server.script_garmin_activity_file_zip();
    let fit_report = client(&fit_server)
        .fetch_activity(&fetch_request("1234567890", ImportFormat::Fit))
        .expect("the FIT fetch answers a report");
    let fit_activity = fit_report.activity.expect("the parsed FIT activity");
    assert_eq!(json_activity.samples, fit_activity.samples);
    assert_eq!(json_activity.gaps, fit_activity.gaps);
    // The device identity agrees on the id and the roles; the display name is
    // the FIT's own product name ("Edge 830") where the file names one and the
    // listing's manufacturer name where the JSON stream names none.
    assert_eq!(
        json_activity.devices[0].device,
        fit_activity.devices[0].device
    );
    assert_eq!(
        json_activity.devices[0].roles,
        fit_activity.devices[0].roles
    );
    assert_eq!(fit_activity.devices[0].name, "Edge 830");
}

#[test]
fn a_zero_heart_rate_of_the_details_stream_is_no_reading_not_a_value() {
    let rows = vec![sb_testkit::GarminDetailsRow {
        offset_ms: 0,
        power_w: Some(180),
        cadence_rpm: Some(88),
        heart_rate_bpm: Some(0),
        speed_mps: Some(6.7),
    }];
    let body = garmin_activity_details_body(GARMIN_FIXTURE_START_EPOCH_MS, &rows);
    let server = FakeIntervalsServer::start();
    server.script_garmin_token();
    server.script_garmin_activity_details(body);
    let report = client(&server)
        .fetch_activity(&fetch_request("1234567890", ImportFormat::Json))
        .expect("the fetch answers a report");
    let activity: ImportedActivity = report.activity.expect("the parsed activity");
    assert_eq!(
        activity.samples[0].heart_rate_bpm, None,
        "the details stream reports no reading as 0 bpm"
    );
    assert_eq!(
        activity.samples[0].source.metric,
        Metric::Power,
        "power still decides the source metric"
    );
}

#[test]
fn a_malformed_activity_is_unparsable_and_never_a_partly_converted_activity() {
    // A file that is neither a ZIP nor a FIT file.
    let server = FakeIntervalsServer::start();
    server.script_garmin_token();
    server.script(FakeAnswer::bytes(
        200,
        b"this is not an activity file".to_vec(),
    ));
    let report = client(&server)
        .fetch_activity(&fetch_request("1234567890", ImportFormat::Fit))
        .expect("the fetch answers a report");
    assert_eq!(report.outcome, ImportActivityOutcome::Unparsable);
    assert!(report.activity.is_none(), "no partly converted activity");
    let text = report.error_text.expect("the reason");
    assert!(!text.contains(DUMMY_KEY), "{text}");

    // A details answer without a single row.
    let server = FakeIntervalsServer::start();
    server.script_garmin_token();
    server.script_garmin_activity_details(
        r#"{"activityId":1,"metricDescriptors":[],"activityDetailMetrics":[]}"#,
    );
    let report = client(&server)
        .fetch_activity(&fetch_request("1234567890", ImportFormat::Json))
        .expect("the fetch answers a report");
    assert_eq!(report.outcome, ImportActivityOutcome::Unparsable);

    // A ZIP whose entry is not a FIT file.
    let server = FakeIntervalsServer::start();
    server.script_garmin_token();
    server.script(FakeAnswer::bytes(
        200,
        sb_testkit::GARMIN_ZIP_FIXTURE[..40].to_vec(),
    ));
    let report = client(&server)
        .fetch_activity(&fetch_request("1234567890", ImportFormat::Fit))
        .expect("the fetch answers a report");
    assert_eq!(
        report.outcome,
        ImportActivityOutcome::Unparsable,
        "a truncated ZIP is caught, never half-read"
    );
}

#[test]
fn a_refused_key_is_auth_rejected_and_the_key_never_reaches_the_error_text() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(
        403,
        format!("{{\"message\":\"forbidden for API key {DUMMY_KEY}\"}}"),
    ));
    let report = client(&server)
        .list_activities(&list_request(None))
        .expect("the listing answers a report");
    assert_eq!(report.outcome, ImportListOutcome::AuthRejected);
    assert_eq!(report.http_status, Some(403));
    let text = report.error_text.expect("the redacted reason");
    assert!(!text.contains(DUMMY_KEY), "the key is stripped: {text}");
    assert!(text.contains("••••"), "the key's place is marked: {text}");
    assert_eq!(server.request_count(), 1, "a refused token stops the call");

    // The same on a fetch: a refused credential at the data call.
    let server = FakeIntervalsServer::start();
    server.script_garmin_token();
    server.script(FakeAnswer::new(
        401,
        format!("{{\"message\":\"token rejected\",\"key\":\"{DUMMY_KEY}\"}}"),
    ));
    let report = client(&server)
        .fetch_activity(&fetch_request("1234567890", ImportFormat::Fit))
        .expect("the fetch answers a report");
    assert_eq!(report.outcome, ImportActivityOutcome::AuthRejected);
    let text = report.error_text.expect("the redacted reason");
    assert!(!text.contains(DUMMY_KEY), "{text}");
}

#[test]
fn a_rate_limit_carries_its_wait_and_a_bad_gateway_fails() {
    // 429 with Retry-After on the token exchange.
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::retry_after_seconds(120));
    let report = client(&server)
        .list_activities(&list_request(None))
        .expect("the listing answers a report");
    assert_eq!(report.outcome, ImportListOutcome::RateLimited);
    assert_eq!(report.retry_after_s, Some(120));

    // 503 on the listing.
    let server = FakeIntervalsServer::start();
    server.script_garmin_token();
    server.script(FakeAnswer::new(503, "{\"message\":\"unavailable\"}"));
    let report = client(&server)
        .list_activities(&list_request(None))
        .expect("the listing answers a report");
    assert_eq!(report.outcome, ImportListOutcome::Failed);
    assert_eq!(report.http_status, Some(503));

    // 429 on the activity file.
    let server = FakeIntervalsServer::start();
    server.script_garmin_token();
    server.script(FakeAnswer::retry_after_seconds(30));
    let report = client(&server)
        .fetch_activity(&fetch_request("1234567890", ImportFormat::Fit))
        .expect("the fetch answers a report");
    assert_eq!(report.outcome, ImportActivityOutcome::RateLimited);
    assert_eq!(report.retry_after_s, Some(30));

    // No answer at all: the client's timeout.
    let server = FakeIntervalsServer::start();
    server.script_garmin_token();
    server.script_timeout();
    let report = client(&server)
        .list_activities(&list_request(None))
        .expect("the listing answers a report");
    assert_eq!(report.outcome, ImportListOutcome::Failed);
    assert_eq!(report.http_status, None);
}

#[test]
fn the_wrong_destination_and_an_empty_base_url_are_refused_through_the_port() {
    let empty = GarminConnect::new("");
    let request = ImportListRequest {
        destination: SyncDestination::Garmin,
        since_epoch_ms: None,
        api_key: Secret::new(DUMMY_KEY),
    };
    let err = empty
        .list_activities(&request)
        .expect_err("an empty base URL cannot be attempted");
    assert!(
        matches!(err, sb_ports::PortError::Unavailable(_)),
        "{err:?}"
    );

    let server = FakeIntervalsServer::start();
    let ready = client(&server);
    let mut wrong = list_request(None);
    wrong.destination = SyncDestination::Intervals;
    let err = ready
        .list_activities(&wrong)
        .expect_err("the client reads the pull-only destination only");
    assert!(
        matches!(err, sb_ports::PortError::Unavailable(_)),
        "{err:?}"
    );
    assert_eq!(server.request_count(), 0);
}

#[test]
fn the_half_fit_download_is_accepted_and_the_date_helpers_agree_with_the_fixture() {
    // The file endpoint's documented answer is a ZIP; an unwrapped FIT file is
    // accepted too (the same bytes without the ZIP framing).
    let server = FakeIntervalsServer::start();
    server.script_garmin_token();
    server.script(FakeAnswer::bytes(
        200,
        sb_testkit::GARMIN_FIT_FIXTURE.to_vec(),
    ));
    let report = client(&server)
        .fetch_activity(&fetch_request("1234567890", ImportFormat::Fit))
        .expect("the fetch answers a report");
    assert_eq!(report.outcome, ImportActivityOutcome::Imported);
    assert_eq!(report.activity.expect("parsed").samples.len(), 4);

    assert_eq!(utc_date(GARMIN_FIXTURE_START_EPOCH_MS), "2025-12-29");
    assert_eq!(utc_date(0), "1970-01-01");
    assert_eq!(
        parse_gmt_timestamp(GARMIN_FIXTURE_START_TIME_GMT),
        Some(GARMIN_FIXTURE_START_EPOCH_MS)
    );
    assert_eq!(parse_gmt_timestamp("2025-12-30T00:00:00"), None);
    assert_eq!(parse_gmt_timestamp("2025-02-30 00:00:00"), None);
    assert_eq!(parse_gmt_timestamp("not a timestamp"), None);
    assert_eq!(garmin_token_body().split_whitespace().count(), 1);
}

// --- the failure curves of the endpoints (BE-83, SYNC-10) -------------------

#[test]
fn a_token_answer_that_is_not_one_token_is_a_failed_listing_and_no_key_leaks() {
    // An empty body and a body of several words are not one access token.
    for body in ["", "two tokens here"] {
        let server = FakeIntervalsServer::start();
        server.script(FakeAnswer::new(200, body));
        let report = client(&server)
            .list_activities(&list_request(None))
            .expect("the listing answers a report");
        assert_eq!(report.outcome, ImportListOutcome::Failed, "body {body:?}");
        assert_eq!(report.http_status, Some(200));
        let text = report.error_text.expect("a reason line");
        assert!(text.contains("not one access token"), "{text}");
        assert!(!text.contains(DUMMY_KEY), "no key in {text}");
        assert_eq!(server.request_count(), 1, "no data call followed");
    }
}

#[test]
fn a_failing_token_exchange_maps_its_status_and_its_wait() {
    // A 500 at the token endpoint is a failed listing with its status.
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(500, "upstream exploded"));
    let report = client(&server)
        .list_activities(&list_request(None))
        .expect("the listing answers a report");
    assert_eq!(report.outcome, ImportListOutcome::Failed);
    assert_eq!(report.http_status, Some(500));
    assert_eq!(report.retry_after_s, None);
    let text = report.error_text.expect("a reason line");
    assert!(text.contains("500"), "{text}");
    assert!(!text.contains(DUMMY_KEY), "no key in {text}");

    // A 429 at the token endpoint carries the wait of the answer.
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(429, "slow down").with_header("Retry-After", "120"));
    let report = client(&server)
        .list_activities(&list_request(None))
        .expect("the listing answers a report");
    assert_eq!(report.outcome, ImportListOutcome::RateLimited);
    assert_eq!(report.http_status, Some(429));
    assert_eq!(report.retry_after_s, Some(120));
}

#[test]
fn a_token_exchange_that_cannot_reach_the_server_is_a_failed_listing_with_no_status() {
    let mut server = FakeIntervalsServer::start();
    let connect = client(&server);
    server.refuse_connections();
    let report = connect
        .list_activities(&list_request(None))
        .expect("the listing answers a report");
    assert_eq!(report.outcome, ImportListOutcome::Failed);
    assert_eq!(report.http_status, None, "no request reached a server");
    let text = report.error_text.expect("a reason line");
    assert!(text.contains("the token request failed"), "{text}");
    assert!(!text.contains(DUMMY_KEY), "no key in {text}");
}

#[test]
fn the_listing_maps_its_own_refusals_a_rate_limit_a_bad_gateway_and_a_foreign_body() {
    let server = FakeIntervalsServer::start();
    // 401 after a good token exchange.
    server.script_garmin_token();
    server.script(FakeAnswer::new(401, "{\"message\":\"unauthorized\"}"));
    // 429 after a good token exchange, with its wait.
    server.script_garmin_token();
    server.script(FakeAnswer::new(429, "slow down").with_header("Retry-After", "42"));
    // 503 after a good token exchange.
    server.script_garmin_token();
    server.script(FakeAnswer::new(503, "gateway"));
    // 200 with a body that is not the documented activity list.
    server.script_garmin_token();
    server.script(FakeAnswer::new(200, "{\"not\":\"a list\"}"));

    let connect = client(&server);
    let first = connect.list_activities(&list_request(None)).unwrap();
    assert_eq!(first.outcome, ImportListOutcome::AuthRejected);
    assert_eq!(first.http_status, Some(401));
    assert!(!first.error_text.unwrap().contains(DUMMY_KEY));

    let second = connect.list_activities(&list_request(None)).unwrap();
    assert_eq!(second.outcome, ImportListOutcome::RateLimited);
    assert_eq!(second.retry_after_s, Some(42));

    let third = connect.list_activities(&list_request(None)).unwrap();
    assert_eq!(third.outcome, ImportListOutcome::Failed);
    assert_eq!(third.http_status, Some(503));

    let fourth = connect.list_activities(&list_request(None)).unwrap();
    assert_eq!(fourth.outcome, ImportListOutcome::Failed);
    assert_eq!(fourth.http_status, Some(200));
    let text = fourth.error_text.expect("a reason line");
    assert!(text.contains("not the documented activity list"), "{text}");
}

#[test]
fn a_listing_call_that_times_out_is_a_failed_listing_with_no_status() {
    let server = FakeIntervalsServer::start();
    server.script_garmin_token();
    server.script_timeout();
    let report = client(&server)
        .list_activities(&list_request(None))
        .expect("the listing answers a report");
    assert_eq!(report.outcome, ImportListOutcome::Failed);
    assert_eq!(report.http_status, None);
    let text = report.error_text.expect("a reason line");
    assert!(text.contains("the activity list request failed"), "{text}");
    assert!(
        !text.contains(sb_testkit::FAKE_GARMIN_TOKEN),
        "the bearer token never reaches the text: {text}"
    );
}

#[test]
fn a_full_page_of_one_hundred_activities_is_followed_by_the_next_page() {
    let mut summaries = Vec::new();
    for index in 0..100_i64 {
        summaries.push(garmin_activity_summary(
            &format!("{}", 2_000_000 + index),
            GARMIN_FIXTURE_START_EPOCH_MS + index * 1_000,
            GARMIN_FIXTURE_START_TIME_GMT,
            DEVICE_ID,
            "Bulk ride",
        ));
    }
    let server = FakeIntervalsServer::start();
    server.script_garmin_token();
    server.script_garmin_activity_list(garmin_activity_list_body(&summaries));
    server.script_garmin_activity_list(fixture_list());
    let report = client(&server)
        .list_activities(&list_request(None))
        .expect("the listing answers a report");
    assert_eq!(report.outcome, ImportListOutcome::Listed);
    assert_eq!(report.activities.len(), 102, "one full page and the next");
    let requests = server.requests();
    assert_eq!(requests.len(), 3, "one token exchange and two pages");
    assert_eq!(
        requests[1].query_param("start").as_deref(),
        Some("0"),
        "the first page starts at the beginning"
    );
    assert_eq!(
        requests[2].query_param("start").as_deref(),
        Some("100"),
        "the second page asks from the count the first returned"
    );
}

#[test]
fn an_empty_activity_id_is_refused_through_the_port_with_zero_requests() {
    let server = FakeIntervalsServer::start();
    let err = client(&server)
        .fetch_activity(&fetch_request("   ", ImportFormat::Fit))
        .expect_err("an empty activity id is refused");
    assert!(
        matches!(err, sb_ports::PortError::Unavailable(_)),
        "got {err:?}"
    );
    assert_eq!(server.request_count(), 0);
}

#[test]
fn a_fetch_maps_a_refused_token_a_token_rate_limit_and_a_failed_token() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(401, "nope"));
    server.script(FakeAnswer::new(429, "slow").with_header("Retry-After", "7"));
    server.script(FakeAnswer::new(500, "broken"));

    let connect = client(&server);
    let request = fetch_request("1234567890", ImportFormat::Fit);
    let first = connect.fetch_activity(&request).unwrap();
    assert_eq!(first.outcome, ImportActivityOutcome::AuthRejected);
    assert_eq!(first.http_status, Some(401));
    assert!(first.activity.is_none());

    let second = connect.fetch_activity(&request).unwrap();
    assert_eq!(second.outcome, ImportActivityOutcome::RateLimited);
    assert_eq!(second.retry_after_s, Some(7));

    let third = connect.fetch_activity(&request).unwrap();
    assert_eq!(third.outcome, ImportActivityOutcome::Failed);
    assert_eq!(third.http_status, Some(500));
    assert!(third.activity.is_none());
}

#[test]
fn a_fetch_of_a_refusing_answer_maps_its_status_and_a_binary_error_body() {
    let server = FakeIntervalsServer::start();
    // The data call itself answers 403 (a token was issued first).
    server.script_garmin_token();
    server.script(FakeAnswer::new(403, "forbidden"));
    // Then a 429 with a wait.
    server.script_garmin_token();
    server.script(FakeAnswer::new(429, "slow").with_header("Retry-After", "11"));
    // Then a 500 whose body is not valid UTF-8 (a binary error page).
    server.script_garmin_token();
    server.script(FakeAnswer::bytes(500, vec![0xff, 0xfe, 0x00, 0x41]));

    let connect = client(&server);
    let request = fetch_request("1234567890", ImportFormat::Fit);
    let refused = connect.fetch_activity(&request).unwrap();
    assert_eq!(refused.outcome, ImportActivityOutcome::AuthRejected);
    assert_eq!(refused.http_status, Some(403));

    let limited = connect.fetch_activity(&request).unwrap();
    assert_eq!(limited.outcome, ImportActivityOutcome::RateLimited);
    assert_eq!(limited.retry_after_s, Some(11));

    let failed = connect.fetch_activity(&request).unwrap();
    assert_eq!(failed.outcome, ImportActivityOutcome::Failed);
    assert_eq!(failed.http_status, Some(500));
    let text = failed.error_text.expect("a reason line");
    assert!(text.contains("500"), "{text}");
    assert!(!text.contains(DUMMY_KEY));
}

#[test]
fn a_fetch_that_times_out_is_a_failed_fetch_with_no_status() {
    let server = FakeIntervalsServer::start();
    server.script_garmin_token();
    server.script_timeout();
    let report = client(&server)
        .fetch_activity(&fetch_request("1234567890", ImportFormat::Fit))
        .expect("the fetch answers a report");
    assert_eq!(report.outcome, ImportActivityOutcome::Failed);
    assert_eq!(report.http_status, None);
    let text = report.error_text.expect("a reason line");
    assert!(text.contains("the activity fetch failed"), "{text}");
    assert!(!text.contains(sb_testkit::FAKE_GARMIN_TOKEN), "{text}");
}
