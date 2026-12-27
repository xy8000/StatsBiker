//! The Strava activity upload client (BE-80, SYNC-11, D-V4-4, D-V4-10).
//!
//! [`StravaUpload`] is the second [`UploadPort`] implementation beside
//! [`crate::IntervalsUpload`]: the ride upload to Strava behind the same
//! queue, the same switch and the same credential rules, with its own
//! endpoint, its own credential header and its own application rate limit.
//! It uses the same `ureq` 3.6 blocking client with the default `rustls` TLS
//! stack (D-V4-4) — the crate's allowlist stays `ureq` only — and writes no
//! HTTP source of its own.
//!
//! **The request** (Strava API documentation, `developers.strava.com/docs/uploads/`
//! and `/docs/reference/` and `/docs/rate-limits/`, read 2026-12-26):
//! `POST {base}/api/v3/uploads` as `multipart/form-data` with the parts
//! `file` = the ride's FIT bytes (`application/octet-stream`, the request's
//! `file_name`), `data_type` = `fit`, `external_id` = the stable
//! `statsbiker:<ride id>` and the destination's mapped fields (SYNC-12,
//! BE-81) as the adapter's own form fields: `name`, `description`,
//! `visibility=only_me` for the privacy field and `sport_type` (e.g. `Ride`).
//! Each mapped field is sent only while the field mapping has it on — an
//! opted-out field is absent from the request.
//! The credential travels as `Authorization: Bearer <token>` — the OAuth
//! access token the athlete's Strava credential holds (the adapter holds no
//! token; it arrives with each [`UploadRequest`] as the [`sb_ports::Secret`]).
//!
//! **The answer** (same documentation):
//!
//! | answer | outcome |
//! |---|---|
//! | 201 created — the upload status object with a null `error` | `Uploaded` + the upload id as `remote_id` |
//! | 201 with a non-null `error` (a processing error, an unreadable file, a duplicate) | `Permanent` |
//! | 401/403 | `AuthRejected`, no retry hint |
//! | 429 | `RateLimited`, the wait read from the answer (below) |
//! | 5xx | `Retryable` |
//! | any other status (400, an unexpected 2xx/3xx) | `Permanent` |
//! | no HTTP answer (timeout, refused connection, DNS/TLS/transport error) | `Unreachable` |
//!
//! **The upload id is the remote id** (SYNC-11: "record the upload ID"): the
//! documented upload status object names it in `id_str` (the 64-bit-safe
//! string form; `id` is the fallback) and that id is what the store writes as
//! the ride's `remote_id`. Strava processes the file asynchronously and
//! answers the separate activity id only on its status poll
//! (`GET /api/v3/uploads/{id}`), which this card does not call: the upload id
//! is the identifier the destination returned for the upload, recorded once
//! and never overwritten by a retry (D-V4-7).
//!
//! **The application rate limit** (SYNC-11, `docs/rate-limits/`): Strava
//! answers `429 Too Many Requests` when the application's 15-minute or daily
//! budget is exhausted and reports both on every answer as
//! `X-RateLimit-Limit: <15-minute limit>,<daily limit>` and
//! `X-RateLimit-Usage: <15-minute usage>,<daily usage>` (the 15-minute window
//! resets at 0/15/30/45 minutes after the hour, the daily window at midnight
//! UTC). A `Retry-After` header, when present, is honoured first; otherwise
//! the wait is the distance to the reset of the exhausted window — to the
//! next quarter hour for the 15-minute budget, to midnight UTC for the daily
//! budget — read against the answer's `Date` header (the server's clock; the
//! local clock only when `Date` is absent). When the answer names no budget
//! at all the port answers `None` and the caller's ladder decides (D-V4-10).
//!
//! `error_text` is the status line plus the answer's message, with the
//! `Bearer <token>` header value and the raw token stripped (`••••`) before
//! it leaves the adapter: the token can never reach a report, an audit row, a
//! log line or a test's failure output (§2.3 item 12, NFR-20).
//!
//! **No retry and no sleep here**: one [`UploadPort::upload`] call is one
//! attempt; the ladder, the `Retry-After` comparison and the state transition
//! belong to the use case (D-V4-10).

use std::fmt;
use std::time::Duration;

use sb_ports::{
    CredentialProbeOutcome, CredentialProbePort, CredentialProbeReport, CredentialProbeRequest,
    PortError, SyncDestination, UploadOutcome, UploadPort, UploadReport, UploadRequest,
};

use crate::upload::{
    JsonCursor, Secrets, build_agent, error_text, now_epoch_seconds, parse_http_date, redact,
    retry_after_seconds,
};

/// The production base URL of the destination: a constructor argument of
/// [`StravaUpload::new`] — production passes this value, tests pass
/// [`sb_testkit::FakeIntervalsServer::base_url`]'s loopback URL.
pub const DEFAULT_BASE_URL: &str = "https://www.strava.com";

/// The documented upload path (`POST /api/v3/uploads`).
pub const UPLOADS_PATH: &str = "/api/v3/uploads";

/// The documented athlete identity path (`GET /api/v3/athlete`), read by the
/// read-only credential probe (#455) with `Authorization: Bearer <token>`.
pub const ATHLETE_PATH: &str = "/api/v3/athlete";

/// The multipart part the endpoint reads for the ride file.
pub const FILE_PART_NAME: &str = "file";

/// The documented `data_type` of a FIT file.
pub const DATA_TYPE_FIT: &str = "fit";

/// The documented `visibility` value of a private activity (`only_me`,
/// `developers.strava.com/docs/reference`, uploads): the multipart field the
/// `privacy` mapping writes (`Private`, SYNC-12, BE-81).
pub const VISIBILITY_ONLY_ME: &str = "only_me";

/// The MIME type of the FIT part (`application/octet-stream`).
pub const FILE_PART_MIME: &str = "application/octet-stream";

/// The default whole-request budget: 30 s (connect + send + read). Tests set a
/// short budget with [`StravaUpload::with_timeout`] so the scripted timeout
/// scenario stays under two seconds (D-V4-17).
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// The two rate-limit windows Strava reports (`docs/rate-limits/`): the
/// 15-minute window resetting at 0/15/30/45 minutes after the hour and the
/// daily window resetting at midnight UTC.
const SHORT_WINDOW_SECONDS: i64 = 900;
const DAILY_WINDOW_SECONDS: i64 = 86_400;

/// The Strava upload client behind [`UploadPort`] (`ureq` + `rustls`,
/// D-V4-4).
///
/// `new(base_url)` is the constructor; the base URL is the only difference
/// between production (`https://www.strava.com`) and the tests (the fake
/// server's loopback URL). The client is synchronous, owns its timeout and
/// holds no credential — the token arrives with each [`UploadRequest`].
pub struct StravaUpload {
    base_url: String,
    timeout: Duration,
    agent: ureq::Agent,
}

impl StravaUpload {
    /// Build a client for `base_url` with the default 30 s budget. Leading
    /// and trailing whitespace and trailing `/` characters are trimmed so
    /// `https://www.strava.com/` and `https://www.strava.com` post the same
    /// path. An empty base URL makes every upload a permanent
    /// [`PortError::Unavailable`] before any request.
    pub fn new(base_url: impl Into<String>) -> Self {
        let base_url = base_url.into().trim().trim_end_matches('/').to_string();
        let timeout = DEFAULT_TIMEOUT;
        Self {
            base_url,
            timeout,
            agent: build_agent(timeout),
        }
    }

    /// Replace the whole-request timeout budget (connect + send + read). A
    /// test points this at a few hundred milliseconds for the scripted
    /// timeout answer; production keeps the 30 s default.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self.agent = build_agent(timeout);
        self
    }

    /// The normalised base URL this client posts to.
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// The configured whole-request timeout budget.
    pub fn timeout(&self) -> Duration {
        self.timeout
    }
}

impl fmt::Debug for StravaUpload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StravaUpload")
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .finish()
    }
}

impl UploadPort for StravaUpload {
    fn upload(&self, request: &UploadRequest) -> Result<UploadReport, PortError> {
        if request.destination != SyncDestination::Strava {
            return Err(PortError::Unavailable(
                "the Strava client uploads to the strava destination only",
            ));
        }
        if self.base_url.is_empty() {
            return Err(PortError::Unavailable(
                "the Strava upload base URL is empty",
            ));
        }

        // The credential forms the redaction has to strip from any answer
        // text: the whole `Bearer <token>` header value and the raw token.
        let secrets = Secrets::for_bearer(request.api_key.expose());

        let part = ureq::unversioned::multipart::Part::bytes(request.fit_bytes.as_slice())
            .file_name(&request.file_name)
            .mime_str(FILE_PART_MIME)
            .map_err(|_| PortError::Unavailable("invalid multipart mime type"))?;
        let mut form = ureq::unversioned::multipart::Form::new()
            .text("data_type", DATA_TYPE_FIT)
            .text("external_id", request.external_id.as_str());
        // SYNC-12, BE-81: the adapter's own documented multipart fields
        // (`POST /api/v3/uploads`: `name`, `description`, `sport_type`, and
        // the privacy restriction `visibility=only_me`). An opted-out field
        // is absent from the request.
        if let Some(name) = &request.fields.name {
            form = form.text("name", name.as_str());
        }
        if let Some(description) = &request.fields.description {
            form = form.text("description", description.as_str());
        }
        if request.fields.private == Some(true) {
            form = form.text("visibility", VISIBILITY_ONLY_ME);
        }
        if let Some(sport_type) = &request.fields.sport_type {
            form = form.text("sport_type", sport_type.as_str());
        }
        let form = form.part(FILE_PART_NAME, part);
        let url = format!("{}{UPLOADS_PATH}", self.base_url);
        let answer = self
            .agent
            .post(&url)
            .header("Authorization", secrets.authorization.as_str())
            .send(form);

        match answer {
            Ok(response) => Ok(report_for_response(response, &secrets)),
            Err(error) => Ok(UploadReport {
                outcome: UploadOutcome::Unreachable,
                http_status: None,
                remote_id: None,
                retry_after_s: None,
                error_text: Some(redact(&format!("upload request failed: {error}"), &secrets)),
            }),
        }
    }
}

impl CredentialProbePort for StravaUpload {
    /// One authenticated read-only `GET /api/v3/athlete` with the OAuth
    /// access token (#455): the documented athlete identity endpoint. The
    /// destination's 2xx is `Accepted`, 401/403 is `AuthRejected`, every other
    /// status — and every transport failure — is `Failed` with the redacted
    /// status line and message. Nothing is uploaded and nothing is written;
    /// `error_text` never carries the token or the `Authorization` value.
    fn probe_credential(
        &self,
        request: &CredentialProbeRequest,
    ) -> Result<CredentialProbeReport, PortError> {
        if request.destination != SyncDestination::Strava {
            return Err(PortError::Unavailable(
                "the Strava client probes the strava destination only",
            ));
        }
        if self.base_url.is_empty() {
            return Err(PortError::Unavailable("the Strava base URL is empty"));
        }
        let secrets = Secrets::for_bearer(request.api_key.expose());
        let url = format!("{}{ATHLETE_PATH}", self.base_url);
        let answer = self
            .agent
            .get(&url)
            .header("Authorization", secrets.authorization.as_str())
            .call();
        match answer {
            Ok(mut response) => {
                let status = response.status();
                let code = status.as_u16();
                let reason = status.canonical_reason();
                let body = response.body_mut().read_to_string().unwrap_or_default();
                let (outcome, error_text) = match code {
                    200..=299 => (CredentialProbeOutcome::Accepted, None),
                    401 | 403 => (
                        CredentialProbeOutcome::AuthRejected,
                        Some(error_text(code, reason, &body, &secrets)),
                    ),
                    _ => (
                        CredentialProbeOutcome::Failed,
                        Some(error_text(code, reason, &body, &secrets)),
                    ),
                };
                Ok(CredentialProbeReport {
                    outcome,
                    http_status: Some(code),
                    error_text,
                })
            }
            Err(error) => Ok(CredentialProbeReport {
                outcome: CredentialProbeOutcome::Failed,
                http_status: None,
                error_text: Some(redact(
                    &format!("credential probe request failed: {error}"),
                    &secrets,
                )),
            }),
        }
    }
}

/// The fields of the documented upload status object this client reads: the
/// upload id (`id_str`, the 64-bit-safe string form, with `id` as the
/// fallback) and the processing `error` (null on success).
#[derive(Debug, Default, PartialEq, Eq)]
struct UploadStatus {
    upload_id: Option<String>,
    error: Option<String>,
}

/// Read the documented upload status object from a body. `None` when the
/// body is not a JSON object at all.
fn upload_status_from_body(body: &str) -> Option<UploadStatus> {
    let mut cursor = JsonCursor::new(body);
    cursor.skip_ws();
    cursor.expect(b'{')?;
    let mut status = UploadStatus::default();
    let mut numeric_id: Option<String> = None;
    cursor.skip_ws();
    if cursor.peek() == Some(b'}') {
        cursor.bump();
        return Some(status);
    }
    loop {
        cursor.skip_ws();
        let key = cursor.parse_string()?;
        cursor.skip_ws();
        cursor.expect(b':')?;
        cursor.skip_ws();
        match (key.as_str(), cursor.peek()) {
            ("id_str", Some(b'"')) => status.upload_id = cursor.parse_string(),
            ("id", Some(b'"')) => {
                if numeric_id.is_none() {
                    numeric_id = cursor.parse_string();
                }
            }
            ("id", Some(b'-' | b'0'..=b'9')) => {
                if numeric_id.is_none() {
                    numeric_id = cursor.parse_integer().map(|id| id.to_string());
                }
            }
            ("error", Some(b'"')) => status.error = cursor.parse_string(),
            _ => cursor.skip_value()?,
        }
        cursor.skip_ws();
        match cursor.bump()? {
            b',' => continue,
            b'}' => break,
            _ => return None,
        }
    }
    if status.upload_id.is_none() {
        status.upload_id = numeric_id;
    }
    Some(status)
}

/// Map one HTTP answer to an [`UploadReport`] (SYNC-11, D-V4-10).
fn report_for_response(
    mut response: ureq::http::Response<ureq::Body>,
    secrets: &Secrets,
) -> UploadReport {
    let status = response.status();
    let code = status.as_u16();
    let reason = status.canonical_reason();
    let retry_after_header = header_value(&response, "retry-after");
    let limit_header = header_value(&response, "x-ratelimit-limit");
    let usage_header = header_value(&response, "x-ratelimit-usage");
    // The answer's own instant when it carries a `Date` header (the server's
    // clock, not this machine's), else the local clock.
    let now_epoch_s = header_value(&response, "date")
        .as_deref()
        .and_then(parse_http_date)
        .unwrap_or_else(now_epoch_seconds);
    let body = response.body_mut().read_to_string().unwrap_or_default();

    let (outcome, remote_id, retry_after_s, error_text) = match code {
        201 => match upload_status_from_body(&body) {
            Some(status)
                if status
                    .error
                    .as_deref()
                    .is_some_and(|e| !e.trim().is_empty()) =>
            {
                (
                    UploadOutcome::Permanent,
                    None,
                    None,
                    Some(error_text(code, reason, &body, secrets)),
                )
            }
            Some(status) => (UploadOutcome::Uploaded, status.upload_id, None, None),
            None => (
                UploadOutcome::Permanent,
                None,
                None,
                Some(error_text(
                    code,
                    reason,
                    "the answer was not the documented upload status object",
                    secrets,
                )),
            ),
        },
        401 | 403 => (
            UploadOutcome::AuthRejected,
            None,
            None,
            Some(error_text(code, reason, &body, secrets)),
        ),
        429 => (
            UploadOutcome::RateLimited,
            None,
            strava_rate_limit_wait(
                retry_after_header.as_deref(),
                limit_header.as_deref(),
                usage_header.as_deref(),
                now_epoch_s,
            ),
            Some(error_text(code, reason, &body, secrets)),
        ),
        500..=599 => (
            UploadOutcome::Retryable,
            None,
            None,
            Some(error_text(code, reason, &body, secrets)),
        ),
        _ => (
            UploadOutcome::Permanent,
            None,
            None,
            Some(error_text(code, reason, &body, secrets)),
        ),
    };

    UploadReport {
        outcome,
        http_status: Some(code),
        remote_id,
        retry_after_s,
        error_text,
    }
}

/// One response header as text; `None` when absent or not valid text.
fn header_value(response: &ureq::http::Response<ureq::Body>, name: &str) -> Option<String> {
    response
        .headers()
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

/// The wait in seconds a Strava `429` answer names (SYNC-11, D-V4-10): a
/// `Retry-After` header (delta-seconds or HTTP-date) when present, otherwise
/// the distance to the reset of the exhausted application window —
/// [`SHORT_WINDOW_SECONDS`] (next quarter hour) or [`DAILY_WINDOW_SECONDS`]
/// (midnight UTC) — read from `X-RateLimit-Limit` / `X-RateLimit-Usage`.
/// `None` when the answer names no wait and no exhausted budget: the caller's
/// ladder decides.
fn strava_rate_limit_wait(
    retry_after: Option<&str>,
    limit: Option<&str>,
    usage: Option<&str>,
    now_epoch_s: i64,
) -> Option<u32> {
    if let Some(wait) = retry_after_seconds(retry_after, now_epoch_s) {
        return Some(wait);
    }
    let (limit_short, limit_daily) = parse_limit_pair(limit?)?;
    let (usage_short, usage_daily) = parse_limit_pair(usage?)?;
    let wait = if usage_daily >= limit_daily {
        window_reset_wait(now_epoch_s, DAILY_WINDOW_SECONDS)
    } else if usage_short >= limit_short {
        window_reset_wait(now_epoch_s, SHORT_WINDOW_SECONDS)
    } else {
        return None;
    };
    Some(u32::try_from(wait).unwrap_or(u32::MAX))
}

/// Parse the documented `"<short>,<daily>"` header pair (`100,1000`).
fn parse_limit_pair(value: &str) -> Option<(u64, u64)> {
    let (short, daily) = value.trim().split_once(',')?;
    Some((short.trim().parse().ok()?, daily.trim().parse().ok()?))
}

/// Seconds until the next boundary of a window of `window_s` seconds: the end
/// of the current window, at least one second away (a request that hits the
/// limit exactly on a boundary waits for the next window, never zero).
fn window_reset_wait(now_epoch_s: i64, window_s: i64) -> i64 {
    let offset = now_epoch_s.rem_euclid(window_s);
    if offset == 0 {
        window_s
    } else {
        window_s - offset
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::REDACTED;

    #[test]
    fn the_upload_id_is_read_from_id_str_first_and_from_id_as_the_fallback() {
        let with_string = r#"{"id":123456,"id_str":"2847193642","external_id":"statsbiker:ride-1",
            "error":null,"status":"Your activity is still being processed.","activity_id":null}"#;
        assert_eq!(
            upload_status_from_body(with_string),
            Some(UploadStatus {
                upload_id: Some("2847193642".to_string()),
                error: None,
            })
        );
        let numeric_only = r#"{"id":2847193642,"external_id":null,"error":null,
            "status":"Your activity is still being processed.","activity_id":null}"#;
        assert_eq!(
            upload_status_from_body(numeric_only),
            Some(UploadStatus {
                upload_id: Some("2847193642".to_string()),
                error: None,
            })
        );
        let with_error = r#"{"id":123456,"id_str":"123456","external_id":null,
            "error":"Test_Walk.gpx duplicate of activity 21234316",
            "status":"There was an error processing your activity.","activity_id":null}"#;
        assert_eq!(
            upload_status_from_body(with_error),
            Some(UploadStatus {
                upload_id: Some("123456".to_string()),
                error: Some("Test_Walk.gpx duplicate of activity 21234316".to_string()),
            })
        );
        assert_eq!(upload_status_from_body("not json"), None);
        assert_eq!(upload_status_from_body("<html>oops</html>"), None);
    }

    #[test]
    fn the_rate_limit_wait_is_the_distance_to_the_next_quarter_hour() {
        // 1970-01-01T20:11:05Z is 72 665 s after the epoch: the next
        // quarter-hour boundary is 20:15:00 → 235 s.
        let now = 72_665;
        assert_eq!(window_reset_wait(now, SHORT_WINDOW_SECONDS), 235);
        assert_eq!(
            strava_rate_limit_wait(None, Some("600,30000"), Some("692,29300"), now),
            Some(235)
        );
        // Exactly on a boundary: wait the whole window, never zero.
        assert_eq!(window_reset_wait(72_000, SHORT_WINDOW_SECONDS), 900);
        // A usage below the limit names no exhausted budget.
        assert_eq!(
            strava_rate_limit_wait(None, Some("600,30000"), Some("314,27536"), now),
            None
        );
        // Missing headers: no wait named, the ladder decides.
        assert_eq!(strava_rate_limit_wait(None, None, None, now), None);
        assert_eq!(
            strava_rate_limit_wait(None, Some("600"), Some("692"), now),
            None
        );
    }

    #[test]
    fn the_daily_budget_waits_for_midnight_utc_and_retry_after_wins() {
        let now = 72_665;
        // 20:11:05Z: midnight UTC is 3 h 48 min 55 s away = 13 735 s.
        assert_eq!(window_reset_wait(now, DAILY_WINDOW_SECONDS), 13_735);
        assert_eq!(
            strava_rate_limit_wait(None, Some("600,30000"), Some("692,30001"), now),
            Some(13_735)
        );
        // Both windows exhausted: the daily reset (the later) decides.
        assert_eq!(
            strava_rate_limit_wait(None, Some("600,30000"), Some("700,30000"), now),
            Some(13_735)
        );
        // A Retry-After header is honoured first, delta-seconds or HTTP-date.
        assert_eq!(
            strava_rate_limit_wait(Some("120"), Some("600,30000"), Some("692,29300"), now),
            Some(120)
        );
        assert_eq!(
            strava_rate_limit_wait(
                Some("Thu, 01 Jan 1970 20:15:30 GMT"),
                Some("600,30000"),
                Some("692,29300"),
                now
            ),
            Some(265)
        );
    }

    #[test]
    fn the_client_trims_the_base_url_and_prints_no_credential() {
        let client = StravaUpload::new("  https://www.strava.com/  ");
        assert_eq!(client.base_url(), "https://www.strava.com");
        assert_eq!(client.timeout(), DEFAULT_TIMEOUT);
        let debug = format!("{client:?}");
        assert!(debug.contains("StravaUpload"), "{debug}");
        assert!(!debug.contains("test-key-not-real"), "{debug}");
        let bearer = Secrets::for_bearer("test-key-not-real");
        assert_eq!(bearer.authorization, "Bearer test-key-not-real");
        assert_eq!(
            redact(
                "echo Bearer test-key-not-real and test-key-not-real",
                &bearer
            ),
            format!("echo {REDACTED} and {REDACTED}")
        );
    }
}
