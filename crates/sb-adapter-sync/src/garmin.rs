//! The Garmin Connect Personal API client (BE-83, SYNC-10) behind
//! [`sb_ports::ImportSourcePort`].
//!
//! Garmin Connect is a **pull-only** source: nothing is uploaded, nothing is
//! queued. The client lists the athlete's activities since the last import and
//! fetches one as JSON or as the original FIT file; whatever the wire format
//! carried is parsed into the domain's one [`sb_domain::ImportedActivity`]
//! (BE-82), which the use case converts once into the native ride record
//! (DATA-11).
//!
//! **The API** (Garmin Connect Personal API — the free personal key; the
//! endpoint shapes are the ones the personal-API notes and the community
//! clients record, read 2026-12-26):
//!
//! | call | request | answer |
//! |---|---|---|
//! | token exchange | `POST {base}/personalapitoken-service/personal-api/personal-api-key/token`, header `Authorization: ApiKey <key>` | 200, the body is the **raw access token** (a JWT, not JSON); valid 24 h |
//! | activity list | `GET {base}/activitylist-service/activities/search/activities?start=<offset>&limit=<n>` (+ `startDate=YYYY-MM-DD`), header `Authorization: Bearer <token>` | 200, a JSON array of `SummarizedActivityDTO` (`activityId`, `beginTimestamp` (epoch ms), `startTimeGMT`, `deviceId`, `manufacturer`, …), 100 per page |
//! | activity details (JSON) | `GET {base}/activity-service/activity/{id}/details`, `Bearer` | 200, `metricDescriptors[]` (`key`, `metricsIndex`) + `activityDetailMetrics[].metrics[]` (positional) |
//! | activity file (FIT) | `GET {base}/download-service/files/activity/{id}`, `Bearer`, `Accept: */*` | 200, `application/x-zip-compressed`: a ZIP holding one `.fit` file |
//!
//! **No resampling** (DATA-01, DATA-11): every row the stream carries becomes
//! one sample at its own timestamp — nothing is interpolated, averaged,
//! decimated or dropped. A metric the row (or the FIT record) does not carry
//! stays `None` (no value is invented); a heart-rate reading of `0` in the
//! details stream is the stream's "no reading" and stays `None` as well. A
//! timestamp hole the source shows becomes a gap mark through the domain's own
//! [`sb_domain::GapTracker`] (DEV-06: no sample for longer than twice the
//! expected period) — one source per activity, so one stream is tracked.
//!
//! **The FIT decode is the `fitparser` crate** (never hand-written, PLT-20):
//! the activity file is unzipped (the download is a ZIP) and decoded into
//! `file_id` (the device identity), `session` (`start_time`) and `record`
//! messages (`timestamp`, `power`, `heart_rate`, `cadence`, `speed` /
//! `enhanced_speed`). The JSON details stream is read with the tiny serde-free
//! scanner the upload clients already use (this crate's external allowlist is
//! `ureq`, `fitparser` and `flate2` — no serde, D-V4-4).
//!
//! **The credential never leaks.** The API key crosses only as
//! [`sb_ports::Secret`] (`Debug`/`Display` print `••••`); the access token is
//! fetched inside the call and never stored. Every `error_text` is the status
//! line plus the answer's message with the `ApiKey <key>`, `Bearer <token>`,
//! the raw key and the token stripped (`••••`) — the key can never reach a
//! report, an audit row, a log line or a test's failure output (§2.3 item 12,
//! D-V4-12).
//!
//! **No retry and no sleep here**: one call is one attempt of the use case's
//! run; the run decides whether to stop on a refused credential or a rate
//! limit (D-V4-10).

use std::fmt;
use std::io::Read;
use std::time::Duration;

use fitparser::{FitDataRecord, Value as FitValue};
use sb_domain::{
    DeviceId, DeviceRole, GapTracker, ImportFormat, ImportProvenance, ImportSource,
    ImportedActivity, Metric, Millis, RideDevice, Sample, SourceId, Watt,
};
use sb_ports::{
    ImportActivityOutcome, ImportActivityReport, ImportActivityRequest, ImportListOutcome,
    ImportListReport, ImportListRequest, ImportSourcePort, PortError, RemoteImportActivity,
    SyncDestination,
};

use crate::upload::{JsonCursor, Secrets, build_agent, error_text, redact, retry_after_seconds};

/// The production base URL of the Garmin Connect Personal API.
pub const DEFAULT_BASE_URL: &str = "https://personal.connectapi.garmin.com";

/// The documented token exchange path: `POST`, `Authorization: ApiKey <key>`,
/// the answer body is the raw access token.
pub const TOKEN_PATH: &str = "/personalapitoken-service/personal-api/personal-api-key/token";

/// The documented activity search path (paginated, 100 per page).
pub const ACTIVITIES_PATH: &str = "/activitylist-service/activities/search/activities";

/// The documented activity details path (the JSON representation).
pub const ACTIVITY_DETAILS_PATH: &str = "/activity-service/activity";

/// The documented activity file path (the original FIT file, in a ZIP).
pub const ACTIVITY_FILE_PATH: &str = "/download-service/files/activity";

/// The page size the list endpoint accepts at most (100 per page).
pub const PAGE_LIMIT: u32 = 100;

/// The safety cap on the number of list pages one call follows: a source that
/// answers full pages forever stops here instead of looping (5 000 activities
/// per run).
pub const MAX_LIST_PAGES: u32 = 50;

/// The default whole-request budget: 30 s (connect + send + read). Tests set a
/// short budget with [`GarminConnect::with_timeout`] so the scripted timeout
/// scenario stays under two seconds (D-V4-17).
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// The `Accept` header of the activity-file download: the endpoint answers
/// `406` when asked for `application/json` (the personal-API notes, read
/// 2026-12-26).
const FILE_ACCEPT: &str = "*/*";

/// The prefix of the device identity the client builds from the listing
/// (`garmin-<deviceId>`): the source's own device id, never a name.
pub const GARMIN_DEVICE_PREFIX: &str = "garmin-";

/// The Garmin Connect import client (`ureq` + `rustls`, `fitparser` for the
/// FIT file, `flate2` for the ZIP around it).
///
/// `new(base_url)` is the constructor; the base URL is the only difference
/// between production ([`DEFAULT_BASE_URL`]) and the tests (the fake server's
/// loopback URL). The client is synchronous, owns its timeout and holds no
/// credential — the key arrives with each request as a [`sb_ports::Secret`],
/// the access token is exchanged inside the call and dropped with it.
pub struct GarminConnect {
    base_url: String,
    timeout: Duration,
    agent: ureq::Agent,
}

impl GarminConnect {
    /// The client of the destination at `base_url` (production
    /// [`DEFAULT_BASE_URL`]; tests the fake server's loopback URL).
    pub fn new(base_url: impl Into<String>) -> Self {
        let timeout = DEFAULT_TIMEOUT;
        Self {
            base_url: base_url.into(),
            timeout,
            agent: build_agent(timeout),
        }
    }

    /// Replace the whole-request timeout budget (connect + send + read).
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self.agent = build_agent(timeout);
        self
    }

    /// The configured whole-request timeout budget.
    pub fn timeout(&self) -> Duration {
        self.timeout
    }

    /// The configured base URL.
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// The base URL is the only difference between production and a test
    /// server: the credential is never part of the client's state.
    fn check_ready(&self, destination: SyncDestination) -> Result<(), PortError> {
        if destination != SyncDestination::Garmin {
            return Err(PortError::Unavailable(
                "the Garmin Connect client reads the pull-only garmin destination only",
            ));
        }
        if self.base_url.is_empty() {
            return Err(PortError::Unavailable(
                "the Garmin Connect base URL is empty",
            ));
        }
        Ok(())
    }

    /// Exchange the API key for the access token: `POST` the token path with
    /// `Authorization: ApiKey <key>`; the answer body is the raw token.
    ///
    /// The failure modes the caller maps: 401/403 (the key is refused), 429
    /// (with the wait), any other status or no answer at all.
    fn access_token(&self, key: &str, secrets: &Secrets) -> TokenAnswer {
        let url = format!("{}{TOKEN_PATH}", self.base_url);
        let answer = self
            .agent
            .post(&url)
            .header("Authorization", api_key_header(key).as_str())
            .header("Accept", "text/plain")
            .send_empty();
        match answer {
            Ok(mut response) => {
                let status = response.status();
                let code = status.as_u16();
                let reason = status.canonical_reason();
                let retry_after = retry_after_header(&response);
                let body = response.body_mut().read_to_string().unwrap_or_default();
                match code {
                    200 => {
                        let token = body.trim().to_string();
                        if token.is_empty() || token.split_whitespace().count() != 1 {
                            TokenAnswer::Failed {
                                http_status: Some(code),
                                error_text: Some(error_text(
                                    code,
                                    reason,
                                    "the token answer is not one access token",
                                    secrets,
                                )),
                            }
                        } else {
                            TokenAnswer::Token(token)
                        }
                    }
                    401 | 403 => TokenAnswer::AuthRejected {
                        http_status: Some(code),
                        error_text: Some(error_text(code, reason, &body, secrets)),
                    },
                    429 => TokenAnswer::RateLimited {
                        http_status: Some(code),
                        retry_after_s: retry_after,
                        error_text: Some(error_text(code, reason, &body, secrets)),
                    },
                    _ => TokenAnswer::Failed {
                        http_status: Some(code),
                        error_text: Some(error_text(code, reason, &body, secrets)),
                    },
                }
            }
            Err(error) => TokenAnswer::Failed {
                http_status: None,
                error_text: Some(redact(
                    &format!("the token request failed: {error}"),
                    secrets,
                )),
            },
        }
    }

    /// The activities of one listing call: every page the endpoint answers,
    /// filtered to the activities that start at or after `since`.
    fn list(
        &self,
        request: &ImportListRequest,
        secrets: &Secrets,
    ) -> Result<ImportListReport, PortError> {
        let token = match self.access_token(request.api_key.expose(), secrets) {
            TokenAnswer::Token(token) => token,
            TokenAnswer::AuthRejected {
                http_status,
                error_text,
            } => {
                return Ok(ImportListReport {
                    outcome: ImportListOutcome::AuthRejected,
                    http_status,
                    activities: Vec::new(),
                    retry_after_s: None,
                    error_text,
                });
            }
            TokenAnswer::RateLimited {
                http_status,
                retry_after_s,
                error_text,
            } => {
                return Ok(ImportListReport {
                    outcome: ImportListOutcome::RateLimited,
                    http_status,
                    activities: Vec::new(),
                    retry_after_s,
                    error_text,
                });
            }
            TokenAnswer::Failed {
                http_status,
                error_text,
            } => {
                return Ok(ImportListReport {
                    outcome: ImportListOutcome::Failed,
                    http_status,
                    activities: Vec::new(),
                    retry_after_s: None,
                    error_text,
                });
            }
        };
        let secrets = secrets.with_bearer(&token);
        let since_date = request.since_epoch_ms.map(utc_date);
        let mut activities: Vec<RemoteImportActivity> = Vec::new();
        let mut offset: u32 = 0;
        for _ in 0..MAX_LIST_PAGES {
            let url = format!("{}{ACTIVITIES_PATH}", self.base_url);
            let mut builder = self
                .agent
                .get(&url)
                .header("Authorization", bearer_header(&token).as_str())
                .header("Accept", "application/json")
                .query("start", offset.to_string().as_str())
                .query("limit", PAGE_LIMIT.to_string().as_str());
            if let Some(date) = &since_date {
                builder = builder.query("startDate", date.as_str());
            }
            let mut response = match builder.call() {
                Ok(response) => response,
                Err(error) => {
                    return Ok(ImportListReport {
                        outcome: ImportListOutcome::Failed,
                        http_status: None,
                        activities: Vec::new(),
                        retry_after_s: None,
                        error_text: Some(redact(
                            &format!("the activity list request failed: {error}"),
                            &secrets,
                        )),
                    });
                }
            };
            let status = response.status();
            let code = status.as_u16();
            let reason = status.canonical_reason();
            let retry_after = retry_after_header(&response);
            let body = response.body_mut().read_to_string().unwrap_or_default();
            match code {
                200 => {}
                401 | 403 => {
                    return Ok(ImportListReport {
                        outcome: ImportListOutcome::AuthRejected,
                        http_status: Some(code),
                        activities: Vec::new(),
                        retry_after_s: None,
                        error_text: Some(error_text(code, reason, &body, &secrets)),
                    });
                }
                429 => {
                    return Ok(ImportListReport {
                        outcome: ImportListOutcome::RateLimited,
                        http_status: Some(code),
                        activities: Vec::new(),
                        retry_after_s: retry_after,
                        error_text: Some(error_text(code, reason, &body, &secrets)),
                    });
                }
                _ => {
                    return Ok(ImportListReport {
                        outcome: ImportListOutcome::Failed,
                        http_status: Some(code),
                        activities: Vec::new(),
                        retry_after_s: None,
                        error_text: Some(error_text(code, reason, &body, &secrets)),
                    });
                }
            }
            let page = match activities_from_body(&body) {
                Some(page) => page,
                None => {
                    return Ok(ImportListReport {
                        outcome: ImportListOutcome::Failed,
                        http_status: Some(code),
                        activities: Vec::new(),
                        retry_after_s: None,
                        error_text: Some(error_text(
                            code,
                            reason,
                            "the answer was not the documented activity list",
                            &secrets,
                        )),
                    });
                }
            };
            let page_len = page.len() as u32;
            for activity in page {
                if activity.started_at_epoch_ms >= request.since_epoch_ms.unwrap_or(i64::MIN) {
                    activities.push(activity);
                }
            }
            if page_len < PAGE_LIMIT {
                break;
            }
            offset = offset.saturating_add(page_len);
        }
        Ok(ImportListReport {
            outcome: ImportListOutcome::Listed,
            http_status: Some(200),
            activities,
            retry_after_s: None,
            error_text: None,
        })
    }

    /// One activity in one format: `GET` the details (JSON) or the file (FIT,
    /// zipped) and parse it into the domain's [`ImportedActivity`].
    fn fetch(
        &self,
        request: &ImportActivityRequest,
        secrets: &Secrets,
    ) -> Result<ImportActivityReport, PortError> {
        let activity_id = request.activity_id.trim();
        if activity_id.is_empty() {
            return Err(PortError::Unavailable("the Garmin activity id is empty"));
        }
        let token = match self.access_token(request.api_key.expose(), secrets) {
            TokenAnswer::Token(token) => token,
            TokenAnswer::AuthRejected {
                http_status,
                error_text,
            } => {
                return Ok(activity_report(
                    ImportActivityOutcome::AuthRejected,
                    http_status,
                    None,
                    error_text,
                ));
            }
            TokenAnswer::RateLimited {
                http_status,
                retry_after_s,
                error_text,
            } => {
                return Ok(activity_report_with_wait(
                    ImportActivityOutcome::RateLimited,
                    http_status,
                    retry_after_s,
                    error_text,
                ));
            }
            TokenAnswer::Failed {
                http_status,
                error_text,
            } => {
                return Ok(activity_report(
                    ImportActivityOutcome::Failed,
                    http_status,
                    None,
                    error_text,
                ));
            }
        };
        let secrets = secrets.with_bearer(&token);
        let (url, accept) = match request.format {
            ImportFormat::Json => (
                format!(
                    "{}{ACTIVITY_DETAILS_PATH}/{}/details",
                    self.base_url,
                    encode_path_segment(activity_id)
                ),
                "application/json",
            ),
            ImportFormat::Fit => (
                format!(
                    "{}{ACTIVITY_FILE_PATH}/{}",
                    self.base_url,
                    encode_path_segment(activity_id)
                ),
                FILE_ACCEPT,
            ),
        };
        let mut response = match self
            .agent
            .get(&url)
            .header("Authorization", bearer_header(&token).as_str())
            .header("Accept", accept)
            .call()
        {
            Ok(response) => response,
            Err(error) => {
                return Ok(activity_report(
                    ImportActivityOutcome::Failed,
                    None,
                    None,
                    Some(redact(
                        &format!("the activity fetch failed: {error}"),
                        &secrets,
                    )),
                ));
            }
        };
        let status = response.status();
        let code = status.as_u16();
        let reason = status.canonical_reason();
        let retry_after = retry_after_header(&response);
        let bytes = response.body_mut().read_to_vec().unwrap_or_default();
        match code {
            200 => {}
            401 | 403 => {
                return Ok(activity_report(
                    ImportActivityOutcome::AuthRejected,
                    Some(code),
                    None,
                    Some(error_text(
                        code,
                        reason,
                        &String::from_utf8_lossy(&bytes),
                        &secrets,
                    )),
                ));
            }
            429 => {
                return Ok(activity_report_with_wait(
                    ImportActivityOutcome::RateLimited,
                    Some(code),
                    retry_after,
                    Some(error_text(
                        code,
                        reason,
                        &String::from_utf8_lossy(&bytes),
                        &secrets,
                    )),
                ));
            }
            _ => {
                return Ok(activity_report(
                    ImportActivityOutcome::Failed,
                    Some(code),
                    None,
                    Some(error_text(
                        code,
                        reason,
                        &String::from_utf8_lossy(&bytes),
                        &secrets,
                    )),
                ));
            }
        }
        let parsed = match request.format {
            ImportFormat::Fit => parse_fit(&bytes, request),
            ImportFormat::Json => {
                let text = String::from_utf8_lossy(&bytes);
                parse_details_json(&text, request)
            }
        };
        match parsed {
            Ok(activity) => Ok(activity_report(
                ImportActivityOutcome::Imported,
                Some(code),
                Some(activity),
                None,
            )),
            Err(reason) => Ok(activity_report(
                ImportActivityOutcome::Unparsable,
                Some(code),
                None,
                Some(redact(&reason, &secrets)),
            )),
        }
    }
}

impl fmt::Debug for GarminConnect {
    /// Prints the base URL and the budget, never a credential (the client
    /// holds none).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GarminConnect")
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .finish()
    }
}

impl ImportSourcePort for GarminConnect {
    fn list_activities(&self, request: &ImportListRequest) -> Result<ImportListReport, PortError> {
        self.check_ready(request.destination)?;
        let secrets = Secrets::for_api_key(request.api_key.expose());
        self.list(request, &secrets)
    }

    fn fetch_activity(
        &self,
        request: &ImportActivityRequest,
    ) -> Result<ImportActivityReport, PortError> {
        self.check_ready(request.destination)?;
        let secrets = Secrets::for_api_key(request.api_key.expose());
        self.fetch(request, &secrets)
    }
}

/// What the token exchange answered.
enum TokenAnswer {
    /// The access token (a JWT); held for the duration of one call only.
    Token(String),
    AuthRejected {
        http_status: Option<u16>,
        error_text: Option<String>,
    },
    RateLimited {
        http_status: Option<u16>,
        retry_after_s: Option<u32>,
        error_text: Option<String>,
    },
    Failed {
        http_status: Option<u16>,
        error_text: Option<String>,
    },
}

fn activity_report(
    outcome: ImportActivityOutcome,
    http_status: Option<u16>,
    activity: Option<ImportedActivity>,
    error_text: Option<String>,
) -> ImportActivityReport {
    ImportActivityReport {
        outcome,
        http_status,
        activity,
        retry_after_s: None,
        error_text,
    }
}

fn activity_report_with_wait(
    outcome: ImportActivityOutcome,
    http_status: Option<u16>,
    retry_after_s: Option<u32>,
    error_text: Option<String>,
) -> ImportActivityReport {
    ImportActivityReport {
        outcome,
        http_status,
        activity: None,
        retry_after_s,
        error_text,
    }
}

/// The `Authorization` header value of the token exchange: `ApiKey <key>`.
fn api_key_header(key: &str) -> String {
    format!("ApiKey {key}")
}

/// The `Authorization` header value of the data calls: `Bearer <token>`.
fn bearer_header(token: &str) -> String {
    format!("Bearer {token}")
}

/// The `Retry-After` header of an answer as seconds (delta-seconds or an
/// HTTP-date), `None` when the answer does not carry one.
fn retry_after_header(response: &ureq::http::Response<ureq::Body>) -> Option<u32> {
    let value = response
        .headers()
        .get("retry-after")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    retry_after_seconds(value.as_deref(), crate::upload::now_epoch_seconds())
}

/// Percent-encode one path segment (the activity id): everything but the
/// unreserved characters becomes `%XX`.
fn encode_path_segment(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for byte in segment.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.push_str(&format!("{byte:02X}"));
        }
    }
    out
}

/// The UTC calendar date of an epoch-millisecond instant as `YYYY-MM-DD` —
/// the `startDate` filter of the listing (the endpoint filters by date, so the
/// client asks from the date of the last import and filters the exact instant
/// itself).
pub fn utc_date(epoch_ms: i64) -> String {
    let days = epoch_ms.div_euclid(86_400_000);
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Days since 1970-01-01 to a civil `(year, month, day)` (Howard Hinnant's
/// `civil_from_days`).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    (year, month as u32, day as u32)
}

// --- the activity list ------------------------------------------------------- #

/// Read the JSON array of `SummarizedActivityDTO` of one list page into the
/// [`RemoteImportActivity`] list. `None` when the body is not a JSON array.
fn activities_from_body(body: &str) -> Option<Vec<RemoteImportActivity>> {
    let mut cursor = JsonCursor::new(body);
    cursor.skip_ws();
    cursor.expect(b'[')?;
    let mut activities = Vec::new();
    cursor.skip_ws();
    if cursor.peek() == Some(b']') {
        cursor.bump();
        return Some(activities);
    }
    loop {
        cursor.skip_ws();
        if cursor.peek() == Some(b'{') {
            let parsed = parse_activity_summary(&mut cursor)?;
            activities.push(parsed);
        } else {
            cursor.skip_value()?;
        }
        cursor.skip_ws();
        match cursor.bump()? {
            b',' => continue,
            b']' => return Some(activities),
            _ => return None,
        }
    }
}

/// Read one activity summary of the list: `activityId` (number), the start
/// (`beginTimestamp` epoch ms, or `startTimeGMT` as `YYYY-MM-DD HH:MM:SS`
/// UTC), and the device identity (`deviceId`, `manufacturer`).
fn parse_activity_summary(cursor: &mut JsonCursor<'_>) -> Option<RemoteImportActivity> {
    cursor.expect(b'{')?;
    let mut activity_id: Option<String> = None;
    let mut begin_timestamp: Option<i64> = None;
    let mut start_time_gmt: Option<String> = None;
    let mut device_id: Option<String> = None;
    let mut manufacturer: Option<String> = None;
    cursor.skip_ws();
    if cursor.peek() == Some(b'}') {
        cursor.bump();
        return None;
    }
    loop {
        cursor.skip_ws();
        let key = cursor.parse_string()?;
        cursor.skip_ws();
        cursor.expect(b':')?;
        cursor.skip_ws();
        match key.as_str() {
            "activityId" if activity_id.is_none() => {
                activity_id = Some(parse_id_value(cursor)?);
            }
            "beginTimestamp" if begin_timestamp.is_none() => {
                begin_timestamp = parse_number_or_null(cursor).map(|value| value as i64);
            }
            "startTimeGMT" if start_time_gmt.is_none() && cursor.peek() == Some(b'"') => {
                start_time_gmt = cursor.parse_string();
            }
            "deviceId" if device_id.is_none() => {
                device_id = parse_id_value(cursor);
            }
            "manufacturer" if manufacturer.is_none() && cursor.peek() == Some(b'"') => {
                manufacturer = cursor.parse_string();
            }
            _ => cursor.skip_value()?,
        }
        cursor.skip_ws();
        match cursor.bump()? {
            b',' => continue,
            b'}' => break,
            _ => return None,
        }
    }
    let activity_id = activity_id?;
    let started_at_epoch_ms =
        begin_timestamp.or_else(|| start_time_gmt.as_deref().and_then(parse_gmt_timestamp))?;
    let device = listing_device(device_id.as_deref(), manufacturer.as_deref());
    Some(RemoteImportActivity {
        activity_id,
        started_at_epoch_ms,
        device,
        // Both formats are offered: the original FIT file (the full-fidelity
        // source) first, the JSON details stream second.
        formats: vec![ImportFormat::Fit, ImportFormat::Json],
    })
}

/// The device identity the listing names: `garmin-<deviceId>` with the
/// manufacturer's name as the display name; a listing that names no device id
/// is named after the manufacturer alone (and the FIT's `product_name` takes
/// over when the stream carries one).
fn listing_device(device_id: Option<&str>, manufacturer: Option<&str>) -> RideDevice {
    let manufacturer_name = manufacturer
        .map(|value| {
            let mut chars = value.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .filter(|value| !value.is_empty());
    let (id, name) = match device_id {
        Some(device_id) if !device_id.trim().is_empty() => (
            format!("{GARMIN_DEVICE_PREFIX}{}", device_id.trim()),
            manufacturer_name.unwrap_or_else(|| "Garmin Connect".to_string()),
        ),
        _ => (
            format!("{GARMIN_DEVICE_PREFIX}connect"),
            manufacturer_name.unwrap_or_else(|| "Garmin Connect".to_string()),
        ),
    };
    RideDevice::new(DeviceId::new(id), name, Vec::<DeviceRole>::new())
}

/// A JSON id value: an integer (the documented `activityId` / `deviceId`
/// numbers) or a string; `None` for anything else.
fn parse_id_value(cursor: &mut JsonCursor<'_>) -> Option<String> {
    if cursor.peek() == Some(b'"') {
        cursor.parse_string()
    } else {
        cursor.parse_integer().map(|value| value.to_string())
    }
}

/// `YYYY-MM-DD HH:MM:SS` (UTC, the `startTimeGMT` shape of the activity
/// search) to epoch milliseconds. `None` for anything else.
pub fn parse_gmt_timestamp(text: &str) -> Option<i64> {
    let text = text.trim();
    let bytes = text.as_bytes();
    if bytes.len() != 19
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b' '
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return None;
    }
    let year: i64 = text[0..4].parse().ok()?;
    let month: i64 = text[5..7].parse().ok()?;
    let day: i64 = text[8..10].parse().ok()?;
    let hour: i64 = text[11..13].parse().ok()?;
    let minute: i64 = text[14..16].parse().ok()?;
    let second: i64 = text[17..19].parse().ok()?;
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let days = days_from_civil(year, month, day)?;
    let seconds = days
        .checked_mul(86_400)?
        .checked_add(hour * 3_600 + minute * 60 + second)?;
    seconds.checked_mul(1_000)
}

/// A civil `(year, month, day)` to days since 1970-01-01 (Howard Hinnant's
/// `days_from_civil`); `None` for an impossible date.
fn days_from_civil(year: i64, month: i64, day: i64) -> Option<i64> {
    // Reject a day that does not exist in the month (Feb 30, Apr 31).
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days_in_month = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if day > days_in_month[(month - 1) as usize] {
        return None;
    }
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

// --- the FIT activity file --------------------------------------------------- #

/// Parse the downloaded activity file into the domain's [`ImportedActivity`]:
/// the body is the ZIP the download endpoint answers (one `.fit` inside) or
/// the FIT bytes themselves; the FIT is decoded by `fitparser` (never
/// hand-written, PLT-20).
fn parse_fit(body: &[u8], request: &ImportActivityRequest) -> Result<ImportedActivity, String> {
    let fit_bytes = unwrap_zip(body).ok_or_else(|| {
        "the activity file is neither a ZIP with a FIT file inside nor a FIT file".to_string()
    })?;
    let records = fitparser::from_bytes(&fit_bytes)
        .map_err(|error| format!("the FIT file could not be decoded: {error}"))?;

    let mut product_name: Option<String> = None;
    let mut samples: Vec<Sample> = Vec::new();
    for record in &records {
        match record.kind() {
            fitparser::profile::MesgNum::FileId => {
                product_name = fit_field(record, "product_name").and_then(fit_string);
            }
            fitparser::profile::MesgNum::Record => {
                samples.push(fit_record_sample(record, request, &samples)?);
            }
            _ => {}
        }
    }
    if samples.is_empty() {
        return Err("the FIT file carries no record message".to_string());
    }
    let mut device = request.device.clone();
    if let Some(name) = product_name.filter(|name| !name.trim().is_empty()) {
        device.name = name;
    }
    finish_activity(request, device, samples)
}

/// One FIT `record` message as a [`Sample`] at its own timestamp relative to
/// the activity's start. A metric the record does not carry stays `None`; a
/// record without a timestamp cannot be placed and refuses the file.
fn fit_record_sample(
    record: &FitDataRecord,
    request: &ImportActivityRequest,
    earlier: &[Sample],
) -> Result<Sample, String> {
    let timestamp_s = fit_timestamp(record, "timestamp")
        .ok_or_else(|| "a FIT record carries no timestamp".to_string())?;
    let at_ms = timestamp_s
        .checked_mul(1_000)
        .ok_or_else(|| "a FIT record's timestamp is out of range".to_string())?
        .checked_sub(request.started_at_epoch_ms)
        .ok_or_else(|| "a FIT record's timestamp is out of range".to_string())?;
    if at_ms < 0 {
        return Err(format!(
            "a FIT record at {at_ms} ms lies before the activity's start"
        ));
    }
    let power = fit_field(record, "power")
        .and_then(fit_u16)
        .and_then(|watts| Watt::new(watts).ok());
    let cadence_rpm = fit_field(record, "cadence").and_then(fit_u8);
    let heart_rate_bpm = fit_field(record, "heart_rate")
        .and_then(fit_u8)
        .filter(|bpm| *bpm > 0);
    let speed_kmh = fit_field(record, "speed")
        .or_else(|| fit_field(record, "enhanced_speed"))
        .and_then(fit_speed_kmh);
    let seq = earlier.len() as u64 + 1;
    Ok(Sample {
        seq,
        at: Millis::from_millis(at_ms),
        source: SourceId::new(
            request.device.device.clone(),
            provisional_metric(
                power.is_some(),
                cadence_rpm.is_some(),
                heart_rate_bpm.is_some(),
                speed_kmh.is_some(),
            ),
        ),
        power,
        cadence_rpm,
        heart_rate_bpm,
        speed_kmh,
    })
}

// --- the JSON details stream ------------------------------------------------- #

/// Parse the downloaded details JSON (`metricDescriptors` + the positional
/// `activityDetailMetrics` rows) into the domain's [`ImportedActivity`].
///
/// Only the channels the domain carries are read: `directTimestamp` (epoch
/// ms), `directPower` (W), `directHeartRate` (bpm), `directBikeCadence` /
/// `directCadence` (rpm) and `directSpeed` (m/s). Every other channel (GPS and
/// the rest) is skipped unread.
fn parse_details_json(
    text: &str,
    request: &ImportActivityRequest,
) -> Result<ImportedActivity, String> {
    let mut cursor = JsonCursor::new(text);
    cursor.skip_ws();
    let details = parse_details_object(&mut cursor)
        .ok_or_else(|| "the answer is not the documented activity details object".to_string())?;
    if details.rows.is_empty() {
        return Err("the activity details carry no sample row".to_string());
    }
    let index = |keys: &[&str]| -> Option<usize> {
        keys.iter().find_map(|key| {
            details
                .descriptors
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, index)| *index)
        })
    };
    let time_index = index(&["directTimestamp"])
        .ok_or_else(|| "the details carry no directTimestamp column".to_string())?;
    let power_index = index(&["directPower"]);
    let heart_rate_index = index(&["directHeartRate"]);
    let cadence_index = index(&["directBikeCadence", "directCadence"]);
    let speed_index = index(&["directSpeed"]);

    let mut samples: Vec<Sample> = Vec::with_capacity(details.rows.len());
    for (row_number, row) in details.rows.iter().enumerate() {
        let value_at = |index: Option<usize>| -> Option<f64> {
            index.and_then(|index| row.get(index).copied().flatten())
        };
        let timestamp_ms = value_at(Some(time_index))
            .ok_or_else(|| format!("the details row {} carries no timestamp", row_number + 1))?;
        let at_ms = (timestamp_ms as i64)
            .checked_sub(request.started_at_epoch_ms)
            .ok_or_else(|| "a details row's timestamp is out of range".to_string())?;
        if at_ms < 0 {
            return Err(format!(
                "a details row at {at_ms} ms lies before the activity's start"
            ));
        }
        let power = value_at(power_index).and_then(watt_from_f64);
        let cadence_rpm = value_at(cadence_index).and_then(u8_from_f64);
        // The details stream reports "no reading" as 0 bpm.
        let heart_rate_bpm = value_at(heart_rate_index)
            .and_then(u8_from_f64)
            .filter(|bpm| *bpm > 0);
        let speed_kmh = value_at(speed_index).and_then(speed_kmh_from_mps);
        samples.push(Sample {
            seq: row_number as u64 + 1,
            at: Millis::from_millis(at_ms),
            source: SourceId::new(
                request.device.device.clone(),
                provisional_metric(
                    power.is_some(),
                    cadence_rpm.is_some(),
                    heart_rate_bpm.is_some(),
                    speed_kmh.is_some(),
                ),
            ),
            power,
            cadence_rpm,
            heart_rate_bpm,
            speed_kmh,
        });
    }
    finish_activity(request, request.device.clone(), samples)
}

/// The two sections of the details object, read in one pass.
struct Details {
    descriptors: Vec<(String, usize)>,
    rows: Vec<Vec<Option<f64>>>,
}

fn parse_details_object(cursor: &mut JsonCursor<'_>) -> Option<Details> {
    cursor.expect(b'{')?;
    let mut descriptors = Vec::new();
    let mut rows = Vec::new();
    cursor.skip_ws();
    if cursor.peek() == Some(b'}') {
        cursor.bump();
        return Some(Details { descriptors, rows });
    }
    loop {
        cursor.skip_ws();
        let key = cursor.parse_string()?;
        cursor.skip_ws();
        cursor.expect(b':')?;
        cursor.skip_ws();
        match key.as_str() {
            "metricDescriptors" if cursor.peek() == Some(b'[') => {
                descriptors = parse_descriptors(cursor)?;
            }
            "activityDetailMetrics" if cursor.peek() == Some(b'[') => {
                rows = parse_detail_rows(cursor)?;
            }
            _ => cursor.skip_value()?,
        }
        cursor.skip_ws();
        match cursor.bump()? {
            b',' => continue,
            b'}' => return Some(Details { descriptors, rows }),
            _ => return None,
        }
    }
}

/// `metricDescriptors[]`: each object's `key` (string) and `metricsIndex`
/// (number).
fn parse_descriptors(cursor: &mut JsonCursor<'_>) -> Option<Vec<(String, usize)>> {
    cursor.expect(b'[')?;
    let mut descriptors = Vec::new();
    cursor.skip_ws();
    if cursor.peek() == Some(b']') {
        cursor.bump();
        return Some(descriptors);
    }
    loop {
        cursor.skip_ws();
        if cursor.peek() == Some(b'{') {
            cursor.bump();
            let mut key: Option<String> = None;
            let mut index: Option<usize> = None;
            cursor.skip_ws();
            if cursor.peek() == Some(b'}') {
                cursor.bump();
            } else {
                loop {
                    cursor.skip_ws();
                    let name = cursor.parse_string()?;
                    cursor.skip_ws();
                    cursor.expect(b':')?;
                    cursor.skip_ws();
                    match name.as_str() {
                        "key" if key.is_none() && cursor.peek() == Some(b'"') => {
                            key = cursor.parse_string();
                        }
                        "metricsIndex" if index.is_none() => {
                            index = parse_number_or_null(cursor)
                                .filter(|value| *value >= 0.0)
                                .map(|value| value as usize);
                        }
                        _ => cursor.skip_value()?,
                    }
                    cursor.skip_ws();
                    match cursor.bump()? {
                        b',' => continue,
                        b'}' => break,
                        _ => return None,
                    }
                }
            }
            if let (Some(key), Some(index)) = (key, index) {
                descriptors.push((key, index));
            }
        } else {
            cursor.skip_value()?;
        }
        cursor.skip_ws();
        match cursor.bump()? {
            b',' => continue,
            b']' => return Some(descriptors),
            _ => return None,
        }
    }
}

/// `activityDetailMetrics[]`: each object's `metrics` array of numbers and
/// nulls (positional, indexed by the descriptors' `metricsIndex`).
fn parse_detail_rows(cursor: &mut JsonCursor<'_>) -> Option<Vec<Vec<Option<f64>>>> {
    cursor.expect(b'[')?;
    let mut rows = Vec::new();
    cursor.skip_ws();
    if cursor.peek() == Some(b']') {
        cursor.bump();
        return Some(rows);
    }
    loop {
        cursor.skip_ws();
        if cursor.peek() == Some(b'{') {
            cursor.bump();
            let mut metrics: Option<Vec<Option<f64>>> = None;
            cursor.skip_ws();
            if cursor.peek() == Some(b'}') {
                cursor.bump();
            } else {
                loop {
                    cursor.skip_ws();
                    let name = cursor.parse_string()?;
                    cursor.skip_ws();
                    cursor.expect(b':')?;
                    cursor.skip_ws();
                    match name.as_str() {
                        "metrics" if metrics.is_none() && cursor.peek() == Some(b'[') => {
                            metrics = Some(parse_number_array(cursor)?);
                        }
                        _ => cursor.skip_value()?,
                    }
                    cursor.skip_ws();
                    match cursor.bump()? {
                        b',' => continue,
                        b'}' => break,
                        _ => return None,
                    }
                }
            }
            if let Some(metrics) = metrics {
                rows.push(metrics);
            }
        } else {
            cursor.skip_value()?;
        }
        cursor.skip_ws();
        match cursor.bump()? {
            b',' => continue,
            b']' => return Some(rows),
            _ => return None,
        }
    }
}

/// One JSON array of numbers and `null`s.
fn parse_number_array(cursor: &mut JsonCursor<'_>) -> Option<Vec<Option<f64>>> {
    cursor.expect(b'[')?;
    let mut values = Vec::new();
    cursor.skip_ws();
    if cursor.peek() == Some(b']') {
        cursor.bump();
        return Some(values);
    }
    loop {
        cursor.skip_ws();
        let value = if cursor.peek() == Some(b'n') {
            cursor.skip_value()?;
            None
        } else {
            parse_number_or_null(cursor)
        };
        values.push(value);
        cursor.skip_ws();
        match cursor.bump()? {
            b',' => continue,
            b']' => return Some(values),
            _ => return None,
        }
    }
}

/// A JSON number (integer or fraction/exponent) or `null`; anything else is
/// `None` and the value is skipped.
fn parse_number_or_null(cursor: &mut JsonCursor<'_>) -> Option<f64> {
    let start_mark = cursor.peek()?;
    if start_mark == b'n' {
        cursor.skip_value();
        return None;
    }
    if !(start_mark == b'-' || start_mark.is_ascii_digit()) {
        cursor.skip_value();
        return None;
    }
    let text = cursor.take_number()?;
    text.parse::<f64>().ok().filter(|value| value.is_finite())
}

// --- the FIT helpers --------------------------------------------------------- #

fn fit_field<'a>(record: &'a FitDataRecord, name: &str) -> Option<&'a FitValue> {
    record
        .fields()
        .iter()
        .find(|field| field.name() == name)
        .map(|field| field.value())
}

fn fit_string(value: &FitValue) -> Option<String> {
    match value {
        FitValue::String(text) => Some(text.trim().to_string()).filter(|text| !text.is_empty()),
        _ => None,
    }
}

fn fit_u16(value: &FitValue) -> Option<u16> {
    match value {
        FitValue::UInt16(value) => Some(*value),
        FitValue::UInt8(value) => Some(u16::from(*value)),
        FitValue::UInt32(value) => u16::try_from(*value).ok(),
        FitValue::SInt32(value) => u16::try_from(*value).ok(),
        FitValue::Float64(value) if value.is_finite() && *value >= 0.0 => {
            let rounded = value.round();
            if rounded <= f64::from(u16::MAX) {
                Some(rounded as u16)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn fit_u8(value: &FitValue) -> Option<u8> {
    match value {
        FitValue::UInt8(value) => Some(*value),
        FitValue::UInt16(value) => u8::try_from(*value).ok(),
        _ => None,
    }
}

/// A FIT speed reading (m/s, scaled × 1000 as an integer, or a float as
/// `fitparser` hands `enhanced_speed` back) as the domain's whole km/h.
fn fit_speed_kmh(value: &FitValue) -> Option<u16> {
    match value {
        FitValue::UInt16(scaled) => speed_kmh_from_mps(f64::from(*scaled) / 1_000.0),
        FitValue::UInt32(scaled) => speed_kmh_from_mps(f64::from(*scaled) / 1_000.0),
        FitValue::Float64(mps) => speed_kmh_from_mps(*mps),
        _ => None,
    }
}

/// A FIT timestamp field (`date_time`, which `fitparser` converts to a local
/// zone `DateTime`) as Unix epoch seconds — the instant is zone-independent.
fn fit_timestamp(record: &FitDataRecord, name: &str) -> Option<i64> {
    match fit_field(record, name) {
        Some(FitValue::Timestamp(value)) => Some(value.timestamp()),
        _ => None,
    }
}

// --- the sample conversions -------------------------------------------------- #

fn watt_from_f64(value: f64) -> Option<Watt> {
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    let rounded = value.round();
    if rounded > f64::from(u16::MAX) {
        return None;
    }
    Watt::new(rounded as u16).ok()
}

fn u8_from_f64(value: f64) -> Option<u8> {
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    let rounded = value.round();
    if rounded > f64::from(u8::MAX) {
        return None;
    }
    Some(rounded as u8)
}

fn speed_kmh_from_mps(mps: f64) -> Option<u16> {
    if !mps.is_finite() || mps < 0.0 {
        return None;
    }
    let kmh = (mps * 3.6).round();
    if kmh > f64::from(u16::MAX) {
        return None;
    }
    Some(kmh as u16)
}

/// The source metric of a sample before the activity's one source metric is
/// settled: the channel that carried the sample's primary value (power first,
/// then heart rate, cadence, speed).
fn provisional_metric(
    has_power: bool,
    has_cadence: bool,
    has_heart_rate: bool,
    has_speed: bool,
) -> Metric {
    if has_power {
        Metric::Power
    } else if has_heart_rate {
        Metric::HeartRate
    } else if has_cadence {
        Metric::Cadence
    } else if has_speed {
        Metric::Speed
    } else {
        Metric::Power
    }
}

/// Settle the activity's one source (the listing's device under the metric its
/// stream carries most prominently: power when any sample carries power, else
/// heart rate, cadence, speed), re-label every sample's source to it, derive
/// the gap marks with the domain's own [`GapTracker`] (DEV-06) and build the
/// [`ImportedActivity`] the BE-82 conversion takes.
fn finish_activity(
    request: &ImportActivityRequest,
    device: RideDevice,
    mut samples: Vec<Sample>,
) -> Result<ImportedActivity, String> {
    if samples.is_empty() {
        return Err("the activity carries no sample".to_string());
    }
    let metric = if samples.iter().any(|sample| sample.power.is_some()) {
        Metric::Power
    } else if samples.iter().any(|sample| sample.heart_rate_bpm.is_some()) {
        Metric::HeartRate
    } else if samples.iter().any(|sample| sample.cadence_rpm.is_some()) {
        Metric::Cadence
    } else {
        Metric::Speed
    };
    let source = SourceId::new(device.device.clone(), metric);
    let mut tracker = GapTracker::new();
    let mut gaps = Vec::new();
    for sample in &mut samples {
        sample.source = source.clone();
        if let Some(gap) = tracker.observe(&source, sample.at) {
            gaps.push(gap);
        }
    }
    // The roles the device held on this ride: the metrics its samples carry.
    let mut roles: Vec<DeviceRole> = Vec::new();
    if samples.iter().any(|sample| sample.power.is_some()) {
        roles.push(DeviceRole::Power);
    }
    if samples.iter().any(|sample| sample.cadence_rpm.is_some()) {
        roles.push(DeviceRole::Cadence);
    }
    if samples.iter().any(|sample| sample.heart_rate_bpm.is_some()) {
        roles.push(DeviceRole::HeartRate);
    }
    if samples.iter().any(|sample| sample.speed_kmh.is_some()) {
        roles.push(DeviceRole::Speed);
    }
    let device = RideDevice::new(device.device, device.name, roles);
    let provenance = ImportProvenance::new(
        ImportSource::Garmin,
        request.activity_id.trim(),
        request.format,
    )
    .map_err(|error| format!("the activity provenance is invalid: {error}"))?;
    let started_at_epoch_ms = u64::try_from(request.started_at_epoch_ms)
        .map_err(|_| "the activity start is before the Unix epoch".to_string())?;
    let activity = ImportedActivity {
        provenance,
        started_at_epoch_ms,
        devices: vec![device],
        samples,
        gaps,
    };
    activity
        .validate()
        .map_err(|error| format!("the parsed activity is not importable: {error}"))?;
    Ok(activity)
}

// --- the ZIP around the FIT file --------------------------------------------- #

/// The `.fit` file inside the download answer: a ZIP with one `.fit` entry in
/// it (the documented answer of the file endpoint) — or the FIT bytes
/// themselves when the source answered them unwrapped.
///
/// The ZIP is read minimally: the end-of-central-directory record, the central
/// directory entry of the first `.fit` file (else the first entry), its local
/// header and its data — stored (method 0) or deflated (method 8, through
/// `flate2`). The FIT CRC that `fitparser` validates is the real integrity
/// check; a damaged answer fails there. `None` for anything else.
fn unwrap_zip(body: &[u8]) -> Option<Vec<u8>> {
    if !body.starts_with(b"PK\x03\x04") {
        // No ZIP signature: accept the bytes when they are a FIT file (the
        // ".FIT" marker sits at offset 8 of the 12- or 14-byte header).
        return (body.len() > 12 && &body[8..12] == b".FIT").then(|| body.to_vec());
    }
    let eocd = find_end_of_central_directory(body)?;
    let total_entries =
        u16::from_le_bytes(body.get(eocd + 10..eocd + 12)?.try_into().ok()?) as usize;
    let directory_offset =
        u32::from_le_bytes(body.get(eocd + 16..eocd + 20)?.try_into().ok()?) as usize;
    if total_entries == 0 {
        return None;
    }
    let mut cursor = directory_offset;
    let mut chosen: Option<(usize, u16, usize, usize)> = None;
    for _ in 0..total_entries {
        if body.get(cursor..cursor + 4)? != b"PK\x01\x02" {
            return None;
        }
        let method = u16::from_le_bytes(body.get(cursor + 10..cursor + 12)?.try_into().ok()?);
        let compressed_size =
            u32::from_le_bytes(body.get(cursor + 20..cursor + 24)?.try_into().ok()?) as usize;
        let name_len =
            u16::from_le_bytes(body.get(cursor + 28..cursor + 30)?.try_into().ok()?) as usize;
        let extra_len =
            u16::from_le_bytes(body.get(cursor + 30..cursor + 32)?.try_into().ok()?) as usize;
        let comment_len =
            u16::from_le_bytes(body.get(cursor + 32..cursor + 34)?.try_into().ok()?) as usize;
        let local_offset =
            u32::from_le_bytes(body.get(cursor + 42..cursor + 46)?.try_into().ok()?) as usize;
        let name = body.get(cursor + 46..cursor + 46 + name_len)?;
        let is_fit = name.to_ascii_lowercase().ends_with(b".fit");
        if chosen.is_none() || is_fit {
            chosen = Some((local_offset, method, compressed_size, name_len));
            if is_fit {
                break;
            }
        }
        cursor = cursor
            .checked_add(46)?
            .checked_add(name_len)?
            .checked_add(extra_len)?
            .checked_add(comment_len)?;
    }
    let (local_offset, method, compressed_size, _) = chosen?;
    if body.get(local_offset..local_offset + 4)? != b"PK\x03\x04" {
        return None;
    }
    let name_len = u16::from_le_bytes(
        body.get(local_offset + 26..local_offset + 28)?
            .try_into()
            .ok()?,
    ) as usize;
    let extra_len = u16::from_le_bytes(
        body.get(local_offset + 28..local_offset + 30)?
            .try_into()
            .ok()?,
    ) as usize;
    let data_start = local_offset
        .checked_add(30)?
        .checked_add(name_len)?
        .checked_add(extra_len)?;
    let data_end = data_start.checked_add(compressed_size)?;
    let data = body.get(data_start..data_end)?;
    match method {
        0 => Some(data.to_vec()),
        8 => {
            let mut out = Vec::new();
            let mut decoder = flate2::read::DeflateDecoder::new(data);
            decoder.read_to_end(&mut out).ok()?;
            Some(out)
        }
        _ => None,
    }
}

/// The offset of the end-of-central-directory record: the last `PK\x05\x06`
/// signature whose comment length reaches the end of the body.
fn find_end_of_central_directory(body: &[u8]) -> Option<usize> {
    if body.len() < 22 {
        return None;
    }
    let mut position = body.len() - 22;
    loop {
        if body.get(position..position + 4) == Some(b"PK\x05\x06".as_slice()) {
            let comment_len =
                u16::from_le_bytes(body.get(position + 20..position + 22)?.try_into().ok()?)
                    as usize;
            if position + 22 + comment_len == body.len() {
                return Some(position);
            }
        }
        if position == 0 {
            return None;
        }
        position -= 1;
    }
}
