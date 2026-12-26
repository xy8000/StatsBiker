//! The Garmin Connect fixtures of the import tests (BE-83, SYNC-10).
//!
//! The fake server answers the Garmin Personal API's documented shapes; these
//! builders produce the bodies and carry the committed FIT fixture:
//!
//! * [`FAKE_GARMIN_TOKEN`] — the raw access token the token exchange answers
//!   (a dummy: no real key or token is ever part of the repository);
//! * [`garmin_activity_list_body`] — the `SummarizedActivityDTO[]` of the
//!   activity search (`activityId`, `beginTimestamp` epoch ms,
//!   `startTimeGMT` as `YYYY-MM-DD HH:MM:SS` UTC, `deviceId`, `manufacturer`);
//! * [`garmin_activity_details_body`] — the details object: `metricDescriptors`
//!   (`key` + `metricsIndex`) and the positional `activityDetailMetrics` rows,
//!   with the `direct*` channels the import reads;
//! * [`GARMIN_FIT_FIXTURE`] — one Garmin Edge 830 activity as the original FIT
//!   file (4 records, a 4-second hole before the last one, its own timestamps);
//!   [`GARMIN_ZIP_FIXTURE`] is the same file inside the ZIP the file endpoint
//!   answers (one `.fit` entry, deflated).
//!
//! The FIT fixture and the JSON details builder describe the same recording
//! (start `1_767_000_000_000` ms, the same four ticks), so a test can prove
//! that both wire formats convert to the same samples.

/// The dummy access token the fake token exchange answers. Not a credential:
/// the tests' API key is a dummy too and neither value can reach a report,
/// an audit row or a failure message.
pub const FAKE_GARMIN_TOKEN: &str = "fake-garmin-access-token-not-real";

/// The start instant of the FIT fixture and of the JSON details builder,
/// epoch milliseconds (2025-12-29 09:20:00 UTC).
pub const GARMIN_FIXTURE_START_EPOCH_MS: i64 = 1_767_000_000_000;

/// The `startTimeGMT` of that instant: the space-separated UTC shape the
/// activity search answers (`YYYY-MM-DD HH:MM:SS`).
pub const GARMIN_FIXTURE_START_TIME_GMT: &str = "2025-12-29 09:20:00";

/// The device id the fixture list names (`garmin-<deviceId>` is what the
/// client builds from it).
pub const GARMIN_FIXTURE_DEVICE_ID: &str = "3354680353";

/// The manufacturer word of the fixture list.
pub const GARMIN_FIXTURE_MANUFACTURER: &str = "GARMIN";

/// One Garmin Edge 830 activity as the original FIT file: its `file_id` names
/// the device (`Edge 830`), its four `record` messages sit at 0, 1 000,
/// 2 000 and 6 000 ms (the 4-second hole between the third and the fourth is
/// the source's own silence), the third carries no heart rate and the four
/// carry power, cadence and speed.
pub const GARMIN_FIT_FIXTURE: &[u8] = include_bytes!("fixtures/garmin-edge-830.fit");

/// The same FIT file inside the ZIP the activity-file endpoint answers: one
/// deflated `1234567890.fit` entry.
pub const GARMIN_ZIP_FIXTURE: &[u8] = include_bytes!("fixtures/garmin-edge-830.zip");

/// The token exchange's 200 body: the raw access token, not JSON.
pub fn garmin_token_body() -> String {
    FAKE_GARMIN_TOKEN.to_string()
}

/// One activity summary of the search answer as JSON: the fields the import
/// reads (`activityId`, `beginTimestamp` in epoch milliseconds,
/// `startTimeGMT`, `deviceId`, `manufacturer`) and a couple of the other
/// documented fields the client skips (`activityName`, `activityType`).
pub fn garmin_activity_summary(
    activity_id: &str,
    begin_timestamp_ms: i64,
    start_time_gmt: &str,
    device_id: &str,
    activity_name: &str,
) -> String {
    format!(
        "{{\"activityId\":{activity_id},\"activityName\":\"{activity_name}\",\
         \"startTimeGMT\":\"{start_time_gmt}\",\"startTimeLocal\":\"{start_time_gmt}\",\
         \"beginTimestamp\":{begin_timestamp_ms},\"deviceId\":{device_id},\
         \"manufacturer\":\"{GARMIN_FIXTURE_MANUFACTURER}\",\
         \"activityType\":{{\"typeId\":2,\"typeKey\":\"cycling\"}},\"duration\":6.0,\
         \"distance\":44.6}}"
    )
}

/// The search answer: a JSON array of the given activity summaries, in order.
pub fn garmin_activity_list_body(summaries: &[String]) -> String {
    format!("[{}]", summaries.join(","))
}

/// One details row of the fixture recording: its own timestamp relative to
/// the activity's start and the `direct*` values it carries (`None` = the
/// channel is absent from that row; `Some(0)` is the stream's "no reading").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GarminDetailsRow {
    /// Milliseconds after the activity's start.
    pub offset_ms: i64,
    /// `directPower` in W.
    pub power_w: Option<u16>,
    /// `directBikeCadence` in rpm.
    pub cadence_rpm: Option<u8>,
    /// `directHeartRate` in bpm.
    pub heart_rate_bpm: Option<u8>,
    /// `directSpeed` in m/s.
    pub speed_mps: Option<f64>,
}

/// The four ticks of the fixture recording — the same values the FIT fixture
/// carries (the third row has no heart rate).
pub fn garmin_fixture_rows() -> Vec<GarminDetailsRow> {
    vec![
        GarminDetailsRow {
            offset_ms: 0,
            power_w: Some(180),
            cadence_rpm: Some(88),
            heart_rate_bpm: Some(132),
            speed_mps: Some(6.7),
        },
        GarminDetailsRow {
            offset_ms: 1_000,
            power_w: Some(185),
            cadence_rpm: Some(89),
            heart_rate_bpm: Some(134),
            speed_mps: Some(7.0),
        },
        GarminDetailsRow {
            offset_ms: 2_000,
            power_w: Some(190),
            cadence_rpm: Some(90),
            heart_rate_bpm: None,
            speed_mps: Some(7.2),
        },
        GarminDetailsRow {
            offset_ms: 6_000,
            power_w: Some(195),
            cadence_rpm: Some(90),
            heart_rate_bpm: Some(141),
            speed_mps: Some(7.4),
        },
    ]
}

/// The details object of one activity: `metricDescriptors` in the documented
/// `key` / `metricsIndex` shape (the timestamp column first, then the four
/// channels, plus an unrelated `directElevation` column the import skips) and
/// one `activityDetailMetrics` row per details row, with the channels a row
/// does not carry as `null`.
pub fn garmin_activity_details_body(started_at_epoch_ms: i64, rows: &[GarminDetailsRow]) -> String {
    let descriptors = "[{\"metricsIndex\":0,\"key\":\"directTimestamp\",\"unit\":{\"id\":100,\"key\":\"ms\"}},\
{\"metricsIndex\":1,\"key\":\"directPower\",\"unit\":{\"id\":30,\"key\":\"watts\"}},\
{\"metricsIndex\":2,\"key\":\"directBikeCadence\",\"unit\":{\"id\":40,\"key\":\"rpm\"}},\
{\"metricsIndex\":3,\"key\":\"directHeartRate\",\"unit\":{\"id\":26,\"key\":\"bpm\"}},\
{\"metricsIndex\":4,\"key\":\"directSpeed\",\"unit\":{\"id\":34,\"key\":\"m/s\"}},\
{\"metricsIndex\":5,\"key\":\"directElevation\",\"unit\":{\"id\":33,\"key\":\"m\"}}]";
    let metric_rows: Vec<String> = rows
        .iter()
        .map(|row| {
            let power = row
                .power_w
                .map_or_else(|| "null".to_string(), |value| value.to_string());
            let cadence = row
                .cadence_rpm
                .map_or_else(|| "null".to_string(), |value| value.to_string());
            let heart_rate = row
                .heart_rate_bpm
                .map_or_else(|| "null".to_string(), |value| value.to_string());
            let speed = row
                .speed_mps
                .map_or_else(|| "null".to_string(), |value| format!("{value:?}"));
            format!(
                "{{\"metrics\":[{}, {power}, {cadence}, {heart_rate}, {speed}, 44.6]}}",
                started_at_epoch_ms + row.offset_ms
            )
        })
        .collect();
    format!(
        "{{\"activityId\":1234567890,\"measurementCount\":{},\"metricsCount\":6,\
         \"detailsAvailable\":true,\"metricDescriptors\":{descriptors},\
         \"activityDetailMetrics\":[{}]}}",
        rows.len(),
        metric_rows.join(",")
    )
}
